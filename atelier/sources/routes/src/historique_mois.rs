//! `historique-mois` : tout ce qu'un mois a produit, envoye et recu, pour l'Historique : tous les envois et tous
//! les retours se lisent dans l'onglet Historique.
//!
//! La page Paie est l'endroit ou l'on FAIT le mois ; l'Historique, celui ou l'on VOIT ce qu'il a donne. Cette route
//! rend, pour un mois :
//!
//! - `documents` : chaque fichier de `sorties/<mois>/` et de `sorties/<mois>/envoi/` (les memes listes que
//!   l'Historique : `crate::ouverture::mois_connus`, `crate::archives::pieces_de_l_envoi`), range
//!   par sorte, chacun avec son chemin, que la fenetre ouvre ;
//! - `envois` : chaque ligne du journal des depots du mois (DPAE, DSN, signalements, documents, contrats), TESTS
//!   COMPRIS : le journal ne porte que ce que CE logiciel a envoye (un test d'ailleurs n'y entre pas, `reprise_journal`),
//!   et ce qu'il a envoye se montre partout : le logiciel est d'une transparence totale, ce sont les informations et les
//!   tests de la compagnie ;
//! - sous chaque envoi, ses `retours` dans l'ordre d'arrivee, chacun LU : l'organisme, ce que dit son statut, et ce
//!   que dit sa piece archivee (`lire_piece` : bilans harmonises, NEOReS, organismes complementaires, certificats DPAE,
//!   AER). Le format de l'AGIRC-ARRCO, que personne ne publie, garde son statut et sa piece telle quelle.
//!
//! Ce que les pieces et le journal ne disent pas reste vide : une phrase ne dit que ce qui est la.
//!
//! Lecture seule : rien ne s'ecrit, rien ne part.

use std::path::{Path, PathBuf};

use serde::Serialize;

use documents::{DossierDuMois, SorteDePieceProduite};
use droit::contexte::{Contexte, IdSalarie};
use declarations::dpae::EtatDeLaDpae;
use droit::nature_declaration::NatureDeLaDeclaration;
use socle::mode::Mode;
use droit::organismes::IdentifiantDOrganisme;
use droit::type_declaration::TypeDeLaDeclaration;
use envois::etats;
use envois::journal::Ligne;
use envois::releve_retours::CanalDesRetours;
use envois::retours::{
    self, AnomalieDuRapport, CriticiteOc, CrmOc, DeclencheurNeores, IdDeFlux, NatureDuRetour, Neores, Rapport, ResultatDuControleNeores, StatutDuRetour, SubstituableNeores, TypeDActionNeores,
    GenreDeRetourOc, TypeDInformationCollective, TypeDInformationLu, TypeDeCrmOc, Verdict,
};
use socle::echec::{Classe, Echec, R};
use socle::ecran::Pastille;
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::mois::Mois;
use socle::paris::Moment;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Refus, Route, FORME};
use crate::enveloppe::{en_json, route_inconnue, Charge, Dite, Phrase, Porte, Rendu};
use crate::depots::Designation;
use crate::ecran::{DossierDuRang, EcranRendu, OuEstLeDossier, RangDeLEcran};
use crate::etapes::{Action, ChargeDuGeste, ChargeMois};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::DpaePartie,
    geste: "Montrer ce qui est parti pour la DPAE d'une embauche, et ce qui en est revenu.",
    charge: &ChargeDpaePartie::CHARGE,
    exemple: r#"{"mois":"2026-11","salarie":"FULLER","numero":"FU1.26.01"}"#,
    rend: "un écran qui s'ouvre en boîte : titre (le salarié, l'embauche), fermer ; encarts (rien n'est parti) ; rangs, un par dépôt, du plus ancien au plus récent (titre, dit : quand, puis chaque pièce reçue sans fichier ; pastille ; dossiers : chaque pièce reçue, qui s'ouvre ; actions : le fichier envoyé, en clair par fichier-de-la-declaration quand il est là, sinon piece-partie, qui le refait), puis le taux de PAS (titre ; dit : reçu le, ou pas encore reçu ; pastille : le dernier reçu ; gestes : le redemander, demande du mot de passe)",
    refus: &[FORME, Refus { classe: Classe::Disque, corriger: "le journal des envois, que la phrase dit illisible" }],
    acte: Acte::Lit,
    phrase: 200,
    ecran: Ecran::Boite(Place::Paie),
}, Fiche {
    route: Route::DsnPartie,
    geste: "Montrer ce qui est parti pour la DSN d'un mois, et ce qui en est revenu.",
    charge: &ChargeMois::CHARGE,
    exemple: r#"{"mois":"2026-11"}"#,
    rend: "un écran qui s'ouvre en boîte : titre (le mois), fermer ; encarts (l'échéance, le jour où elle commence à se déposer s'il n'est pas venu, rien n'est parti) ; rangs, un par dépôt, du plus ancien au plus récent (titre, dit : quand, puis chaque pièce reçue sans fichier ; pastille ; dossiers : chaque pièce reçue, qui s'ouvre ; actions : le fichier envoyé, en clair par fichier-de-la-declaration quand il est là, sinon piece-partie, qui le refait)",
    refus: &[FORME, Refus { classe: Classe::Disque, corriger: "le journal des envois, que la phrase dit illisible" }],
    acte: Acte::Lit,
    phrase: 200,
    ecran: Ecran::Boite(Place::Paie),
}, Fiche {
    route: Route::DocumentsPartis,
    geste: "Montrer les documents d'un salarié partis pour un mois, envoi par envoi.",
    charge: &crate::etapes::ChargeDuSalarieDuMois::CHARGE,
    exemple: r#"{"mois":"2026-11","salarie":"FULLER"}"#,
    rend: "un écran qui s'ouvre en boîte : titre (le salarié, le mois), fermer ; encarts (rien n'est parti) ; rangs, un par envoi, du plus ancien au plus récent (titre, dit : quand ; pastille ; actions : chaque fichier parti, piece-partie)",
    refus: &[FORME, Refus { classe: Classe::Disque, corriger: "le journal des envois, que la phrase dit illisible" }],
    acte: Acte::Lit,
    phrase: 200,
    ecran: Ecran::Boite(Place::Paie),
}, Fiche {
    route: Route::HistoriqueMois,
    geste: "Dire l'Historique d'un mois : ses documents, ses envois et ce qui en est revenu.",
    charge: &ChargeMois::CHARGE,
    exemple: r#"{"mois":"2026-11"}"#,
    rend: "mois, et l'écran du mois : ses documents, un rang chacun sous sa sorte (son chemin à ouvrir ; s'il manque, le geste piece-partie qui le refait), ses gestes (déposer dans le Drive), ses envois du plus récent au plus ancien, chacun suivi de ses retours (ce qu'ils disent, leurs anomalies, la pièce à ouvrir, l'adresse où s'acquitte un mandat SEPA)",
    refus: &[FORME, Refus { classe: Classe::Disque, corriger: "le journal des envois ou une liste des bulletins repris, que la phrase dit illisible" }],
    acte: Acte::Lit,
    phrase: 0,
    // Un mois de l'ecran de l'Historique (`historique-ecran`) se deplie sur elle.
    ecran: Ecran::Lecture,
}];

/// La route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::HistoriqueMois => {
            let ChargeMois { mois } = charge.lire()?;
            en_json(historique(porte.ctx, mois)?)
        }
        Route::DpaePartie => en_json(dpae_partie(porte.ctx, charge.lire()?)?),
        Route::DsnPartie => {
            let ChargeMois { mois } = charge.lire()?;
            en_json(dsn_partie(porte.ctx, mois)?)
        }
        Route::DocumentsPartis => en_json(documents_partis(porte.ctx, charge.lire()?)?),
        autre => Err(route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------ les tables

/// La nature et le type d'une declaration (S20.G00.05.001 et .002, `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt`) ;
/// une nature qui n'est pas dite est une DSN.
fn nature_dsn(nature: Option<NatureDeLaDeclaration>, type_: Option<TypeDeLaDeclaration>) -> String {
    let n = match nature {
        Some(n) => n.libelle(),
        None => "DSN",
    };
    match type_ {
        Some(t) if t.remplace() => format!("{} (annule et remplace)", n),
        Some(TypeDeLaDeclaration::Annule) => format!("{} (annulation)", n),
        _ => n.to_string(),
    }
}

// ------------------------------------------------------------------ ce qui se dit, s'il est la

/// Un texte des formes du journal et des retours (`envois`), ou une zone a blanc s'ecrit vide : dit, ou absent.
fn dit(t: &str) -> Option<&str> {
    Some(t).filter(|x| !x.trim().is_empty())
}

/// Un texte facultatif d'un compte rendu, dit s'il porte quelque chose.
fn lu(t: &Option<String>) -> Option<&str> {
    t.as_deref().and_then(dit)
}

/// Un morceau de phrase qui ne se dit que si sa valeur l'est : `avant`, la valeur, `apres` ; rien sinon.
fn morceau(avant: &str, v: Option<&str>, apres: &str) -> String {
    v.into_iter().map(|x| format!("{}{}{}", avant, x, apres)).collect()
}

/// Les valeurs dites, jointes par `sep` ; aucune si aucune n'est dite.
fn joint<'a>(v: impl IntoIterator<Item = Option<&'a str>>, sep: &str) -> Option<String> {
    let dites: Vec<&str> = v.into_iter().flatten().filter(|x| !x.trim().is_empty()).collect();
    (!dites.is_empty()).then(|| dites.join(sep))
}

/// Le pluriel d'un compte : `un` pour un, `plusieurs` sinon.
fn plur(n: usize, un: &'static str, plusieurs: &'static str) -> &'static str {
    if n > 1 { plusieurs } else { un }
}

/// Le nom d'un salarie que porte `cle` : celui de sa fiche, s'il la dit ; sinon la cle elle-meme.
fn qui_de_la_cle(ctx: &Contexte, cle: &IdSalarie) -> String {
    match ctx.salaries.get(cle).map(|s| documents::tableaux_export::qui_souple(s)).filter(|q| !q.is_empty()) {
        Some(q) => q,
        None => cle.to_string(),
    }
}

/// Le salarie d'une ligne de contrat : le nom que la ligne porte (`detail.nom`, « NOM Prenom », ecrit par
/// `crate::contrats::contrat_recu` et `releve_signatures`), sinon celui de sa fiche (`detail.salarie` est sa cle),
/// sinon la cle elle-meme.
fn qui_du_contrat(ctx: &Contexte, nom: &str, cle: &IdSalarie) -> String {
    match dit(nom) {
        Some(n) => n.to_string(),
        None => qui_de_la_cle(ctx, cle),
    }
}

// ------------------------------------------------------------------ ce que la route rend

/// L'Historique d'un mois : sa phrase, le mois, et son ecran (`EcranRendu`) : ses documents sous leur sorte, ses gestes,
/// ses envois suivis de leurs retours.
#[derive(Debug, Serialize)]
struct Historique {
    phrase: Phrase,
    mois: Mois,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDuGeste>,
}

/// UN RANG DE L'ECRAN D'UN MOIS : sa charge est celle de la route de son geste (le mois, une piece a refaire).
type RangDuMois = RangDeLEcran<ChargeDuGeste, SansCharge, SansCharge>;

/// Les mots de l'ecran d'un mois : le bloc de ses documents quand il n'y en a aucun, celui de ses envois, ce qui ouvre
/// un document, la piece d'un retour, l'adresse ou s'acquitte un mandat SEPA.
const LES_DOCUMENTS: &str = "Les documents";
const ENVOIS_ET_RETOURS: &str = "Envois et retours";
const OUVRIR: &str = "Ouvrir";
const OUVRIR_LA_PIECE: &str = "Ouvrir la pièce";
const ACQUITTER_LE_MANDAT: &str = "Acquitter le mandat";
const REFAIRE: Affiche = Affiche::new("Refaire");

impl Dite for Historique {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Un document du mois : son nom lisible, sa sorte, ou il est (un document des sorties du mois, qui se telecharge aussi ;
/// un bulletin que l'import garde, qui s'ouvre sur le poste), et, quand le journal le dit parti et qu'il manque, le
/// geste qui le refait (`refaire` : `piece-partie`).
struct Document {
    nom: String,
    sorte: RubriqueDeLHistorique,
    ou: OuEstLeDossier,
    refaire: Option<GesteDeRoute<ChargeDuGeste, SansCharge, SansCharge>>,
}

impl Document {
    /// Son rang, sous sa sorte : ce qui l'ouvre ; s'il manque, le geste qui le refait.
    fn en_rang(self) -> RangDuMois {
        let rang = RangDeLEcran::dit(self.nom, Vec::new()).dans(self.sorte.libelle());
        match self.refaire {
            Some(g) => RangDeLEcran { gestes: vec![g], ..rang },
            None => RangDeLEcran { dossiers: vec![DossierDuRang { dit: String::new(), ou: self.ou, ouvrir: OUVRIR }], ..rang },
        }
    }
}

/// Un envoi du mois (une ligne du journal), et ce qui en est revenu.
struct Envoi {
    acte: String,
    mode: Mode,
    quand: socle::paris::InstantOuJour,
    identite: String,
    /// Ou en est l'envoi, comme son fait le dit (`etat_de_la_ligne`) : refuse, en attente du bilan, accepte, ou parti.
    pastille: Pastille,
    resume: String,
    retours: Vec<RetourLu>,
    /// Ce qui se dit d'un depot qui attend ses retours (par son flux) et n'en a aucun ; rien sinon.
    retours_dit: Option<&'static str>,
}

impl Envoi {
    /// Son rang, puis celui de chacun de ses retours : ce qui est parti, quand, ou il en est ; un test le dit.
    fn en_rangs(self) -> Vec<RangDuMois> {
        let titre = match self.mode {
            Mode::Test => format!("{} · test", self.acte),
            Mode::Reel => self.acte,
        };
        let mut dit: Vec<String> = Some(self.identite).filter(|i| !i.is_empty()).into_iter().collect();
        dit.extend(self.retours_dit.map(String::from));
        let mut rangs = vec![RangDeLEcran { pastille: Some(self.pastille), etat: Some(self.resume), ..RangDeLEcran::dit(titre, dit).dans(ENVOIS_ET_RETOURS) }];
        rangs.extend(self.retours.into_iter().map(RetourLu::en_rang));
        rangs
    }
}

/// Un retour sous son envoi : son titre, quand (sa reponse, ou la publication d'un retour d'organisme, ecrite telle que
/// la plate-forme la donne : `envois::retours::Annonce`), ce qu'il dit, sa pastille, sa piece ; pour un retour
/// d'organisme, ce que sa piece en dit (`organisme`).
#[derive(Debug, Serialize)]
struct RetourLu {
    titre: String,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    quand: Option<Moment>,
    phrases: Vec<String>,
    pastille: Option<Pastille>,
    /// Relative a la compagnie : la fenetre l'ouvre.
    piece: Option<CheminRelatif>,
    /// L'adresse ou s'acquitte le mandat SEPA qu'un retour de nature 90 au statut KO dit a acquitter, telle que le retour
    /// la porte (`mandat_dit`) ; aucune pour tout autre retour.
    #[serde(skip_serializing_if = "Option::is_none")]
    acquitter: Option<socle::adresse::Url>,
    #[serde(flatten)]
    organisme: Option<RetourDOrganisme>,
}

/// Ce qu'un retour d'organisme dit : en titre, sa nature, quand, l'organisme, son statut et le verdict de sa piece, ses
/// anomalies, et si la piece s'est traduite.
#[derive(Debug, Serialize)]
struct RetourDOrganisme {
    titre_dit: String,
    nature_dit: String,
    quand_dit: Option<String>,
    #[serde(rename = "nature")]
    nature_retour: NatureDuRetour,
    libelle: String,
    organisme: Option<String>,
    statut: Option<StatutDuRetour>,
    verdict: Option<Verdict>,
    anomalies: Vec<Anomalie>,
    traduite: bool,
}

/// Une anomalie d'un retour, telle que la page l'affiche : ce qu'elle dit, et ce qui est dit d'elle.
#[derive(Debug, Serialize)]
struct Anomalie {
    code: Option<String>,
    categorie: Option<String>,
    message: Option<String>,
    rubrique: Option<String>,
    ligne: Option<String>,
    nombre: Option<String>,
    /// Ce qui se dit d'une anomalie qui se repete (« × 3 ») ; rien pour une seule.
    #[serde(skip_serializing_if = "Option::is_none")]
    fois: Option<String>,
    salarie: Option<String>,
}

impl Anomalie {
    fn du_rapport(a: &AnomalieDuRapport) -> Anomalie {
        let o = |t: &str| dit(t).map(String::from);
        let nombre = o(&a.nombre);
        Anomalie { code: o(&a.code), categorie: a.categorie.clone(), message: o(&a.message), rubrique: o(&a.rubrique), ligne: o(&a.ligne), fois: fois(&nombre), nombre, salarie: o(&a.salarie) }
    }

    fn du_message(message: &str) -> Anomalie {
        Anomalie { code: None, categorie: None, message: dit(message).map(String::from), rubrique: None, ligne: None, nombre: None, fois: None, salarie: None }
    }

    /// Ce qu'elle dit, en une ligne : son code, son message, sa categorie, combien de fois, sa rubrique, le salarie ;
    /// aucune : elle ne dit rien.
    fn en_ligne(&self) -> Option<String> {
        let message = joint([self.message.as_deref(), self.categorie.as_deref().map(|c| format!("({})", c)).as_deref(), self.fois.as_deref()], " ");
        joint([self.code.as_deref(), message.as_deref(), self.rubrique.as_deref(), self.salarie.as_deref()], " · ")
    }
}

impl RetourLu {
    /// Son rang, sous son envoi : l'organisme et ce qu'est la piece, quand, ce qu'elle dit et ses anomalies ; ce qui ouvre
    /// la piece, et l'adresse ou s'acquitte un mandat.
    fn en_rang(self) -> RangDuMois {
        let (titre, quand, mut dit) = match &self.organisme {
            Some(o) => (
                match o.organisme.as_deref() {
                    Some(organisme) => format!("Retour · {} — {}", organisme, o.titre_dit),
                    None => format!("Retour · {}", o.titre_dit),
                },
                o.quand_dit.clone(),
                vec![o.nature_dit.clone()],
            ),
            None => (format!("Retour · {}", self.titre), None, Vec::new()),
        };
        dit.extend(self.phrases);
        if let Some(o) = &self.organisme {
            dit.extend(o.anomalies.iter().filter_map(Anomalie::en_ligne));
        }
        let mut dossiers: Vec<DossierDuRang> = self.piece.map(|p| DossierDuRang::fichier(p, OUVRIR_LA_PIECE)).into_iter().collect();
        dossiers.extend(self.acquitter.map(|a| DossierDuRang::en_ligne(a.texte().to_string(), ACQUITTER_LE_MANDAT)));
        RangDeLEcran { pastille: self.pastille, etat: quand, dossiers, ..RangDeLEcran::dit(titre, dit).dans(ENVOIS_ET_RETOURS) }
    }
}

/// Ce qui se dit d'une anomalie que la piece compte `nombre` fois : « × n » au-dela d'une ; rien sinon.
fn fois(nombre: &Option<String>) -> Option<String> {
    nombre.as_deref().filter(|n| *n != "1").map(|n| format!("× {}", n))
}

// ------------------------------------------------------------------ les envois

/// CE QUI EST REVENU D'UN CONTRAT PARTI (`envois::etats::revenus`), lu : le contrat ou l'avenant, de qui, et comment (une
/// reponse « Je signe », une mention a la main, ou son retrait) ; la piece signee s'il y en a une.
fn revenu_lu(ctx: &Contexte, ligne: &Ligne, r: &envois::journal::RetourContrat) -> R<RetourLu> {
    let piece = match (r.avenant, r.numero.as_ref()) {
        (None, Some(n)) => format!("Contrat n° {}", n),
        (None, None) => "Contrat sans numéro".to_string(),
        (Some(a), Some(n)) => format!("Avenant n° {} au contrat n° {}", a, n),
        (Some(a), None) => format!("Avenant n° {} au contrat sans numéro", a),
    };
    let quand = r.quand.dit();
    let (titre, phrase) = if !r.recu {
        (format!("{} : mention « signé » retirée", piece), format!("Mention retirée le {}.", quand))
    } else if r.par_courriel() {
        (format!("{} revenu signé", piece), format!("Signé d'un clic le {}.", quand))
    } else {
        (format!("{} revenu signé", piece), format!("Reçu signé le {}, noté à la main.", quand))
    };
    let signe = match (ligne.mois(), r.fichier_signe.as_ref()) {
        (Some(m), Some(f)) => documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, m)?.chercher(f)?.map(|d| d.chemin(m).joint(f)),
        _ => None,
    };
    Ok(RetourLu {
        titre: format!("{} — {}", titre, qui_du_contrat(ctx, &r.nom, &r.salarie)),
        quand: Some(r.quand),
        phrases: vec![phrase],
        pastille: Some(Pastille::de(if !r.recu { socle::ecran::EtatDEcran::Information } else { socle::ecran::EtatDEcran::Fait }, "signé")),
        piece: signe,
        acquitter: None,
        organisme: None,
    })
}

/// LE FAIT QU'UNE LIGNE DU JOURNAL DIT, en une phrase (`envois::etats::fait` : son acte, quand il est parti, et ce qui en
/// est revenu), dans le ton de ce qui en est revenu (`etat_de_la_ligne`) : refuse, en attente du bilan, ou fait. Le cadre
/// du mois (`etapes::OuEnEstLeMois`) le dit de sa derniere ligne.
pub(crate) fn fait_du_journal(ctx: &Contexte, l: &Ligne) -> crate::Encart {
    let phrase = etats::fait(&acte(ctx, l), l);
    crate::Encart::de(etat_de_la_ligne(l), String::new(), phrase)
}

/// OU EN EST UN ENVOI, une fois : refuse au depot (l'accuse) ou par un retour (le bilan), en rouge ; une DSN ou une DPAE
/// dont le bilan conforme est la (`etats::bilan_conforme`), faite ; sans lui, en attente (l'accuse seul ne tranche pas,
/// regle 5) ; tout autre envoi, qui n'a pas de bilan, fait.
fn etat_de_la_ligne(l: &Ligne) -> socle::ecran::EtatDEcran {
    if !l.accepte() || etats::refuse_par_un_retour(l) {
        socle::ecran::EtatDEcran::Refuse
    } else if !a_un_bilan(l) || etats::bilan_conforme(l) {
        socle::ecran::EtatDEcran::Fait
    } else {
        socle::ecran::EtatDEcran::EnAttente
    }
}

/// Un envoi qu'un bilan tranche : une DSN, une DPAE.
fn a_un_bilan(l: &Ligne) -> bool {
    matches!(l, Ligne::Dsn(_) | Ligne::Dpae(_))
}

/// La pastille d'un envoi de l'historique, de son etat (`etat_de_la_ligne`).
fn pastille_de_la_ligne(l: &Ligne) -> Pastille {
    match etat_de_la_ligne(l) {
        socle::ecran::EtatDEcran::Refuse => Pastille::de(socle::ecran::EtatDEcran::Refuse, "refusé"),
        socle::ecran::EtatDEcran::EnAttente => Pastille::de(socle::ecran::EtatDEcran::EnAttente, "en attente du bilan"),
        e if a_un_bilan(l) => Pastille::de(e, "accepté"),
        e => Pastille::de(e, "parti"),
    }
}

/// L'acte d'une ligne du journal, en mots ; un contrat qui repart dit de qui il est.
pub(crate) fn acte(ctx: &Contexte, l: &Ligne) -> String {
    match l {
        Ligne::Dsn(e) => nature_dsn(e.detail.nature_declaration, e.detail.type_declaration),
        Ligne::Dpae(_) => "DPAE".into(),
        Ligne::Documents(_) => "Documents aux salariés".into(),
        Ligne::ContratSignature(e) => {
            // Ce qu'est chaque papier, sa cle le dit (`ContratParti::piece`) : une ligne qui ne fait partir que des avenants
            // dit « Avenant ».
            let que_des_avenants = !e.detail.contrats.is_empty() && e.detail.contrats.iter().all(|c| c.piece() != envois::journal::PieceDuContrat::Contrat);
            let piece = if que_des_avenants { "Avenant" } else { "Contrat" };
            // « Avenants envoyés à la signature » : la piece et son depart s'accordent au nombre de ce que la ligne porte.
            let (s, place) = if e.detail.contrats.len() > 1 { ("s", etats::PlaceDeLaRemise::RecitPluriel) } else { ("", etats::PlaceDeLaRemise::Recit) };
            let remis = etats::mot_de_la_remise(Some(e.detail.remise), place);
            match e.detail.remise {
                documents::ModeDeRemise::Imprime => format!("{}{} {}, à remettre en main propre", piece, s, remis),
                documents::ModeDeRemise::Courriel => format!("{}{} {}", piece, s, remis),
            }
        }
        Ligne::ContratContresigne(e) => format!("Contrat contresigné renvoyé — {}", qui_du_contrat(ctx, &e.detail.nom, &e.detail.salarie)),
        Ligne::RegularisationCasc(_) => "Régularisation Congés Spectacles".into(),
        Ligne::DossierSalarie(_) => "Dossier d'un salarié".into(),
        Ligne::FicheDemande(_) => "Fiche demandée à un salarié".into(),
    }
}

// ------------------------------------------------------------------ les documents

/// LA RUBRIQUE DE L'HISTORIQUE ou se range un document du mois, dans l'ordre ou elles se lisent (l'ordre du type) ;
/// ecrite par son libelle (`libelle`), dans la reponse de `historique-mois` et la phrase de l'apercu d'un envoi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RubriqueDeLHistorique {
    Bulletins,
    Certificats,
    Attestations,
    Contrats,
    Dpae,
    Dsn,
    DemandesDeTaux,
    /// Les fichiers de l'ancien logiciel (`AEM_…`), que le moteur n'ecrit pas : ce ne sont pas des pieces qu'il produit.
    Aem,
    /// Un document qui n'est d'aucune autre : elle se range apres elles.
    Autres,
}

impl RubriqueDeLHistorique {
    /// Son libelle, tel que l'Historique l'ecrit.
    pub(crate) fn libelle(self) -> &'static str {
        match self {
            RubriqueDeLHistorique::Bulletins => "Bulletins de paie",
            RubriqueDeLHistorique::Certificats => "Certificats Congés Spectacles",
            RubriqueDeLHistorique::Attestations => "Attestations employeur (AER)",
            RubriqueDeLHistorique::Contrats => "Contrats",
            RubriqueDeLHistorique::Dpae => "DPAE",
            RubriqueDeLHistorique::Dsn => "DSN",
            RubriqueDeLHistorique::DemandesDeTaux => "Demandes de taux de prélèvement à la source",
            RubriqueDeLHistorique::Aem => "AEM",
            RubriqueDeLHistorique::Autres => "Autres pièces",
        }
    }
}

impl Serialize for RubriqueDeLHistorique {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.libelle())
    }
}

/// La rubrique de l'Historique ou se range une piece produite.
fn rubrique_de_la_piece(sorte: SorteDePieceProduite) -> RubriqueDeLHistorique {
    use RubriqueDeLHistorique as R;
    match sorte {
        SorteDePieceProduite::Bulletins | SorteDePieceProduite::Bulletin => R::Bulletins,
        SorteDePieceProduite::CertificatsCs | SorteDePieceProduite::CertificatCs => R::Certificats,
        SorteDePieceProduite::Aer => R::Attestations,
        SorteDePieceProduite::Contrat | SorteDePieceProduite::Avenant => R::Contrats,
        SorteDePieceProduite::Dpae => R::Dpae,
        SorteDePieceProduite::Dsn => R::Dsn,
        SorteDePieceProduite::Amorcage => R::DemandesDeTaux,
        SorteDePieceProduite::CertificatDeTravail
        | SorteDePieceProduite::RecuSoldeToutCompte
        | SorteDePieceProduite::AttestationDeStage
        | SorteDePieceProduite::Dossier
        | SorteDePieceProduite::Dossiers
        | SorteDePieceProduite::Impression
        | SorteDePieceProduite::Signature
        | SorteDePieceProduite::SignalementArret
        | SorteDePieceProduite::SignalementReprise
        | SorteDePieceProduite::SignalementFinContrat
        | SorteDePieceProduite::RecapitulatifAccident
        | SorteDePieceProduite::Compta
        | SorteDePieceProduite::Exercice
        | SorteDePieceProduite::FicheDeSalarie => R::Autres,
    }
}

/// CE QUE LA PERSONNE LIT d'une demande de taux de prelevement a la source (le signalement d'amorcage,
/// `amorcage_demande::produire` : `Amorcage<motif>_<salarie>_<AAAAMMJJ>.dsn`, et sa note
/// `Amorcage<motif>_<AAAAMMJJ>_recapitulatif.txt`) : pour qui, et quel jour. Un autre nom se lit tel quel.
fn nom_lisible(ctx: &Contexte, nom: &str) -> String {
    let jour = |t: &str| socle::piece::Zone::lue(t, socle::piece::format::Aaaammjj).valeur().map(|j| j.jj_mm_aaaa());
    let Some(reste) = (match SorteDePieceProduite::du_nom(nom) {
        Some((SorteDePieceProduite::Amorcage, r)) => r.get(3..),
        _ => None,
    }) else {
        return nom.to_string();
    };
    if let Some(j) = reste.strip_suffix("_recapitulatif.txt").and_then(jour) {
        return format!("Note des demandes du {}", j);
    }
    if let Some((cle, j)) = reste.strip_suffix(".dsn").and_then(|s| s.rsplit_once('_')).and_then(|(c, t)| Some((IdSalarie::lire(c).ok()?, jour(t)?))) {
        return format!("Taux de {}, demandé le {}", qui_de_la_cle(ctx, &cle), j);
    }
    nom.to_string()
}

/// CE QUI DIT QUEL ENVOI C'EST, en mots : pour qui (une demande de taux nomme son salarie), le numero de depot que
/// l'organisme lui a donne (celui qu'on cite pour le retrouver chez lui), et ou il est parti. Le nom du fichier n'y
/// figure pas : la piece s'ouvre depuis « Les documents ».
fn identite(ctx: &Contexte, l: &Ligne) -> String {
    let mut morceaux: Vec<String> = Vec::new();
    if let Some(fichier) = l.fichier() {
        let lisible = nom_lisible(ctx, fichier.texte());
        if lisible != fichier.texte() {
            morceaux.push(lisible);
        }
    }
    if let Some(f) = l.flux() {
        morceaux.push(format!("numéro de dépôt {}", f));
    }
    match dit(l.destinataire()) {
        None => {}
        Some("net-entreprises") => morceaux.push("sur net-entreprises".into()),
        Some("urssaf") => morceaux.push("à l'Urssaf".into()),
        Some(autre) => morceaux.push(format!("à {}", autre)),
    }
    morceaux.join(" · ")
}

/// La rubrique d'un document, par le debut de son nom : celle de sa piece produite, `Aem` pour un fichier de l'ancien
/// logiciel, sinon `Autres`.
pub(crate) fn rubrique_de(nom: &str) -> RubriqueDeLHistorique {
    match SorteDePieceProduite::du_nom(nom) {
        Some((s, _)) => rubrique_de_la_piece(s),
        None if nom.starts_with("AEM_") => RubriqueDeLHistorique::Aem,
        None => RubriqueDeLHistorique::Autres,
    }
}

/// Les documents du mois : les fichiers de `sorties/<mois>/`, lui seul, et les PDF de
/// `sorties/<mois>/envoi/` (`pieces_de_l_envoi`). Une archive `.zip` n'est que l'emballage
/// du fichier de meme nom qui part au depot : elle ne se liste pas.
fn documents(ctx: &Contexte, mois: Mois, lignes: &[Ligne]) -> R<Vec<Document>> {
    let mut out: Vec<Document> = Vec::new();
    let sorties = DossierDuMois::Sorties.chemin(mois);
    let envoi = DossierDuMois::Envoi.chemin(mois);
    let noms = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.noms(DossierDuMois::Sorties)?;
    for nom in noms.into_iter().filter(|n| !n.texte().ends_with(".zip")) {
        out.push(Document { sorte: rubrique_de(nom.texte()), ou: OuEstLeDossier::document_du_mois(sorties.joint(&nom)), refaire: None, nom: nom.into() });
    }
    for nom in crate::archives::pieces_de_l_envoi(ctx, mois)? {
        out.push(Document { sorte: rubrique_de(&nom), ou: OuEstLeDossier::document_du_mois(envoi.joint(&NomDeFichier::lire(&nom)?)), refaire: None, nom });
    }
    // CE QUE LE JOURNAL DIT PARTI, meme si son fichier manque : son geste (`refaire`) appelle `piece-partie`, qui le
    // refait (`depart::piece_partie`) et rend son chemin.
    for (nom, quoi) in pieces_du_journal(lignes) {
        if out.iter().any(|d| d.nom == nom.texte()) {
            continue;
        }
        // Le dossier du mois de ce qu'il est : sa piece, ou les sorties du mois pour le fichier d'un depot ou un fichier pose.
        let ou = OuEstLeDossier::document_du_mois(quoi.dossier().chemin(mois).joint(&nom));
        let refaire = GesteDeRoute::avec_cases(Route::PiecePartie, ChargeDuGeste::from(crate::documents::ChargePiecePartie { mois, fichier: nom.clone() }), REFAIRE, Vec::new(), SansCharge {}, SansCharge {});
        out.push(Document { sorte: rubrique_de(nom.texte()), ou, refaire: Some(refaire), nom: nom.into() });
    }
    // LES BULLETINS QUE L'ANCIEN LOGICIEL A FAITS, tels que l'import les garde : ce sont les bulletins du mois. Ils
    // restent dans `import/`, que `/fichier-ecrit` ne sert pas : ils s'ouvrent sur le poste.
    for b in import::mois::bulletins_repris(&ctx.lu, mois)? {
        let nom = format!("Bulletin de {} (ancien logiciel)", qui_de_la_cle(ctx, &b.salarie));
        out.push(Document { nom, sorte: RubriqueDeLHistorique::Bulletins, ou: OuEstLeDossier::Fichier { fichier: b.chemin }, refaire: None });
    }
    for d in out.iter_mut() {
        d.nom = nom_lisible(ctx, &d.nom);
    }
    // Dans l'ordre des rubriques, les autres pieces a la fin.
    out.sort_by_key(|d| d.sorte);
    Ok(out)
}

/// Les noms des pieces que les lignes acceptees du journal d'un mois disent parties : le fichier d'un depot, les contrats
/// d'une demande de signature, les pieces d'un envoi de documents ; chacun avec ce qu'il est, par l'acte de sa ligne (le
/// fichier d'une DSN ou d'une DPAE, `Depose` ; sinon une piece d'un envoi, `de_l_envoi`).
fn pieces_du_journal(lignes: &[Ligne]) -> Vec<(NomDeFichier, documents::FichierDuJournal)> {
    let mut noms: Vec<(NomDeFichier, documents::FichierDuJournal)> = Vec::new();
    let mut noter = |n: &NomDeFichier, de: fn(&str) -> documents::FichierDuJournal| {
        if !noms.iter().any(|(m, _)| m == n) {
            noms.push((n.clone(), de(n.texte())));
        }
    };
    for l in lignes.iter().filter(|l| l.accepte()) {
        let de: fn(&str) -> documents::FichierDuJournal = match l {
            Ligne::Dsn(_) | Ligne::Dpae(_) => |_| documents::FichierDuJournal::Depose,
            Ligne::Documents(_) | Ligne::ContratSignature(_) | Ligne::ContratContresigne(_) | Ligne::RegularisationCasc(_) | Ligne::DossierSalarie(_) | Ligne::FicheDemande(_) => documents::FichierDuJournal::de_l_envoi,
        };
        if let Some(f) = l.fichier() {
            noter(f, de);
        }
        match l {
            Ligne::ContratSignature(e) => e.detail.contrats.iter().for_each(|c| noter(&c.fichier, de)),
            Ligne::ContratContresigne(e) => e.detail.contrats.iter().for_each(|c| noter(&c.fichier, de)),
            Ligne::Documents(e) => e.detail.salaries.iter().flat_map(|s| &s.pieces).for_each(|p| noter(p, de)),
            _ => {}
        }
    }
    noms
}

// ------------------------------------------------------------------ les retours, lus

/// Le refus d'un dossier des retours qui ne se lit pas : la phrase en mots, le dossier et l'erreur a part.
#[track_caller]
fn retours_illisibles(dossier: &Path, e: std::io::Error) -> Echec {
    socle::echec::refus_avec(
        "Le dossier des retours ne se lit pas.",
        socle::echec::Lieu { chemin: Some(dossier.to_string_lossy().into_owned()), detail: Some(e.to_string()), ..Default::default() },
    )
}

/// Les noms des pieces archivees d'un dossier des retours, dans l'ordre. Un mois a plusieurs dizaines de retours : le
/// dossier se liste une fois par geste, et chacun y cherche la sienne.
struct ArchivesDesRetours(Vec<String>);

/// Le dossier `dossier` liste ; aucun nom s'il n'existe pas.
fn archives_des_retours(dossier: &Path) -> R<std::sync::Arc<ArchivesDesRetours>> {
    disque::forme::une_fois_par_geste(dossier, || {
        let mut noms: Vec<String> = Vec::new();
        match std::fs::read_dir(dossier) {
            Ok(lus) => {
                for e in lus {
                    noms.push(e.map_err(|x| retours_illisibles(dossier, x))?.file_name().to_string_lossy().into_owned());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(retours_illisibles(dossier, e)),
        }
        noms.sort();
        Ok(ArchivesDesRetours(noms))
    })
}

/// La piece archivee d'un retour : `retours/[dpae/]AAAAMMJJ-hhmmss_natureN_<flux>[~cle].<ext>` (`envois::releve_retours::nom_d_archive`,
/// qui nomme `sansflux` un retour sans flux) : celle de sa publication, la premiere quand plusieurs OPS en ont publie ; sans publication datee, la premiere de sa nature
/// pour ce flux (`etats::archive_du_retour`). Aucune s'il n'y en a pas ; un dossier des retours qui ne se lit pas le dit.
fn piece_du_retour(racine: &Path, canal: CanalDesRetours, flux: Option<&IdDeFlux>, nature: NatureDuRetour, publication: Option<Moment>) -> R<Option<PathBuf>> {
    let dossier = canal.chemin(racine);
    let flux: String = match flux {
        Some(f) => f.texte().chars().take(24).collect(),
        None => "sansflux".into(),
    };
    let suffixe = format!("_nature{}_{}", nature, flux);
    let archives = archives_des_retours(&dossier)?;
    let noms: Vec<&String> = archives.0.iter().filter(|n| envois::releve_retours::radical_d_archive(n).ends_with(&suffixe)).collect();
    let horo = publication.map(socle::paris::ecrit::compacte::texte).map(|p| format!("{}-{}", &p[..8], &p[8..]));
    // Une publication datee n'a que sa piece : celle d'une autre publication du meme flux dirait un autre retour.
    let choisi = match horo {
        Some(h) => noms.iter().find(|n| n.starts_with(&h)),
        None => noms.first(),
    };
    Ok(choisi.map(|c| dossier.join(c)))
}

/// Ce qu'on lit d'une piece, en phrases.
struct Lecture {
    titre: String,
    /// L'organisme que la piece nomme (NEOReS : `RO.B002.R005` ; OC : le producteur du compte rendu), s'il le dit.
    organisme: Option<String>,
    phrases: Vec<String>,
    anomalies: Vec<Anomalie>,
    traduite: bool,
    /// Ce que la piece dit d'elle-meme (un rapport harmonise : `OK`, `ANO`, `KO`), si elle le dit.
    verdict: Option<Verdict>,
}

impl Lecture {
    fn nouvelle(titre: impl Into<String>) -> Lecture {
        Lecture { titre: titre.into(), organisme: None, phrases: Vec::new(), anomalies: Vec::new(), traduite: true, verdict: None }
    }
}

/// Une piece lue : le certificat DPAE (nature 41 du canal DPAE, `dpae::lire_certificat`), un rapport au format
/// harmonise (`retours::lire_rapport`), une archive d'AER (`retours::aer_spectacle`), un PDF. Autre chose ne se
/// traduit pas : son format est dit, ce qui l'empeche de se lire aussi, et la piece s'ouvre telle quelle.
fn lire_piece(o: &[u8], canal: CanalDesRetours, nature: NatureDuRetour, format: Option<retours::FormatDuRetour>) -> Lecture {
    if canal == CanalDesRetours::Dpae && nature == NatureDuRetour::CertificatDpae {
        let texte: String = o.iter().map(|&b| b as char).collect();
        match declarations::dpae::lire_certificat(&texte) {
            Ok(lignes) if !lignes.is_empty() => {
                let mut l = Lecture::nouvelle("Certificat de conformité des DPAE");
                for x in &lignes {
                    let qui = joint([lu(&x.identite.nom), lu(&x.identite.prenoms)], " ");
                    let etat = match &x.etat {
                        EtatDeLaDpae::Enregistree { dossier } => format!("enregistrée, dossier {}", dossier),
                        EtatDeLaDpae::DejaExistante { .. } => "déjà enregistrée auparavant".to_string(),
                        EtatDeLaDpae::Refusee { .. } => format!("refusée : {} — {}", x.code, x.code.libelle()),
                    };
                    l.phrases.push(format!("{}{} : {}.", morceau("", qui.as_deref(), ""), morceau(" (embauche du ", x.embauche.map(|j| j.iso()).as_deref(), ")"), etat));
                }
                return l;
            }
            Ok(_) => {}
            Err(m) => {
                let mut l = Lecture::nouvelle("Certificat de conformité des DPAE");
                l.phrases.push(format!("Ce certificat ne se lit pas : {}", m.phrase));
                return l;
            }
        }
    }
    if o.starts_with(b"%PDF") {
        let mut l = Lecture::nouvelle("Pièce PDF");
        l.phrases.push("Un document PDF : il s'ouvre tel quel.".into());
        return l;
    }
    if o.starts_with(b"PK") {
        let mut l = Lecture::nouvelle("Archive d'attestations employeur (AER)");
        match retours::aer_spectacle(o) {
            Ok(aer) if !aer.is_empty() => {
                let n = aer.len();
                l.phrases.push(format!("{} attestation{} employeur rematérialisée{} :", n, plur(n, "", "s"), plur(n, "", "s")));
                for a in &aer {
                    l.phrases.push(format!("{}{}", a.qui, morceau(" (période ", a.periode.map(|m| m.to_string()).as_deref(), ")")));
                }
                l.phrases.push("Chaque AER se range aussi parmi les documents du mois, prête à partir au salarié.".into());
            }
            Ok(_) => match retours::membres_du_zip(o) {
                Ok(m) => l.phrases.push(format!("Une archive de {} fichier{}, sans attestation.", m.len(), plur(m.len(), "", "s"))),
                Err(m) => l.phrases.push(format!("Cette archive ne se lit pas : {}", m.phrase)),
            },
            Err(m) => l.phrases.push(format!("Cette archive ne se lit pas : {}", m.phrase)),
        }
        return l;
    }
    // Un format qui ne se lit pas n'est pas celui de la piece : le suivant s'essaie, et ce qui l'empeche se dit a la fin.
    let mut pas_lus: Vec<String> = Vec::new();
    match retours::lire_rapport(o) {
        Ok(Some(rapport)) => return rapport_lu(&rapport, o, nature),
        Ok(None) => {}
        Err(m) => pas_lus.push(m.phrase),
    }
    match retours::lire_neores(o) {
        Ok(Some(crm)) => return neores_lu(&crm),
        Ok(None) => {}
        Err(m) => pas_lus.push(m.phrase),
    }
    match retours::lire_crm_oc(o) {
        Ok(Some(crm)) => return crm_oc_lu(&crm),
        Ok(None) => {}
        Err(m) => pas_lus.push(m.phrase),
    }
    let mut l = Lecture::nouvelle("Compte rendu");
    l.traduite = false;
    l.phrases.push(match format {
        // Le format temporaire de l'AGIRC-ARRCO (guide v6.8, « Documents de reference », [7] : `Schéma XSD RC V07.xsd`,
        // `accuseReceptionDSNDTO.xsd`, `notificationCcmdDSNDTO.xsd`) n'est publie ni avec le guide, ni sur net-entreprises,
        // ni sur agirc-arrco.fr (releve du 20/10/2026 : `atelier/reference/sources/gip-mds-api-dsn/LISEZ-MOI.md`).
        Some(retours::FormatDuRetour::AgircArrco) => "Ce compte rendu de l'AGIRC-ARRCO est dans un format que l'AGIRC-ARRCO ne publie pas : ce logiciel ne peut donc pas le traduire. Le statut ci-dessus est celui que donne net-entreprises, et la pièce s'ouvre telle quelle.".to_string(),
        _ => "Cette pièce n'a pas la forme que son format annonce : ce logiciel ne sait pas la lire. Le statut ci-dessus est celui que donne net-entreprises, et la pièce s'ouvre telle quelle.".to_string(),
    });
    l.phrases.extend(pas_lus);
    l
}

/// Un rapport au format harmonise (`retours::lire_rapport`), dit en phrases : son titre, son message, l'envoi, chaque
/// declaration, les informations, les taux communiques (nature 114), les anomalies, et le verdict de la piece.
fn rapport_lu(rapport: &Rapport, o: &[u8], nature: NatureDuRetour) -> Lecture {
    let titre = match (lu(&rapport.libelle), lu(&rapport.type_rapport)) {
        (Some(libelle), _) => libelle.to_string(),
        // Un type de rapport sans libelle (BIS, CID...) : le libelle de la nature qui le porte, s'il y en a un.
        (None, Some(t)) => match nature.libelle() {
            Some(l) => l.to_string(),
            None => format!("Rapport {}", t),
        },
        (None, None) => "Compte rendu".into(),
    };
    let mut l = Lecture::nouvelle(titre);
    if let Some(m) = &rapport.message {
        l.phrases.push(m.clone());
    }
    if rapport.essai_reel == Some(Mode::Test) {
        l.phrases.push("Envoi d'essai (test) : rien n'est déclaré ni conservé.".into());
    }
    let etat = rapport.etat_envoi;
    if let Some(v) = etat {
        l.phrases.push(format!("L'envoi est {} ({}).", v.de_l_envoi(), v.code()));
    }
    for d in &rapport.declarations {
        let verdict = match d.etat {
            Some(e) => format!("{} ({})", e.en_mots(), e.code()),
            None => "sans état".to_string(),
        };
        l.phrases.push(format!(
            "{}{}{} : {}.",
            nature_dsn(d.nature_declaration, d.type_declaration),
            morceau(" de ", d.mois.map(|m| m.to_string()).as_deref(), ""),
            morceau(", ordre ", d.ordre.map(|o| o.to_string()).as_deref(), ""),
            verdict
        ));
    }
    for i in &rapport.informations {
        let quoi = match &i.type_information {
            Some(TypeDInformationLu::Prevu(TypeDInformationCollective::Atmp)) => "Information : taux accident du travail et maladie professionnelle".to_string(),
            Some(TypeDInformationLu::Prevu(TypeDInformationCollective::Bmcc)) => "Information : bonus-malus de la contribution chômage".to_string(),
            Some(TypeDInformationLu::NonPrevu(autre)) => format!("Information ({})", autre),
            None => "Information".to_string(),
        };
        // Chaque donnee par le nom de sa balise, dit en mots : le schema des bilans les nomme en minuscules liees d'un
        // blanc souligne (`date_calcul`, `donnees_paie`, et les balises generiques de `rubriques` : VT2.2, l. 296-322).
        let donnees: Vec<String> = i.donnees.iter().map(|d| format!("{} : {}", d.nom.replace('_', " "), d.valeur)).collect();
        l.phrases.push(if donnees.is_empty() { format!("{}.", quoi) } else { format!("{} — {}.", quoi, donnees.join(" ; ")) });
    }
    if nature == NatureDuRetour::TauxPas {
        match retours::taux_pas_d_octets(o) {
            Ok(t) => l.phrases.push(format!("{} taux de prélèvement à la source communiqué{}.", t.releves.len(), plur(t.releves.len(), "", "s"))),
            Err(m) => l.phrases.push(format!("Les taux de prélèvement à la source communiqués ne se lisent pas : {}", m.phrase)),
        }
    }
    l.anomalies = rapport.anomalies.iter().map(Anomalie::du_rapport).collect();
    // LE VERDICT EST CELUI DE LA PIECE : France Travail publie son compte rendu « cinéma, spectacle »
    // (nature 45) toujours au statut ANOBLOQUANTE, même quand il ne relève rien (guide « De la DSN à l'attestation
    // employeur », v3.2, p. 10, dépose dans `net-entreprises-base-connaissances/`). Ce que dit la piece passe devant.
    let verdicts: Vec<Verdict> = etat.into_iter().chain(rapport.declarations.iter().filter_map(|d| d.etat)).collect();
    l.verdict = if verdicts.contains(&Verdict::Ko) {
        Some(Verdict::Ko)
    } else if verdicts.contains(&Verdict::Ano) || !l.anomalies.is_empty() {
        Some(Verdict::Ano)
    } else if verdicts.contains(&Verdict::Ok) {
        Some(Verdict::Ok)
    } else {
        None
    };
    l
}

/// La premiere lettre en capitale.
fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}

/// Un compte rendu NEOReS (`retours::lire_neores`, d'apres le cahier technique NEOReS 2026.1.2 et 2027.1.0,
/// `atelier/reference/sources/neores/`), dit en phrases : qui l'emet et pourquoi, la periode, la conformite, chaque
/// action attendue (en anomalie : le code du traitement, son libelle, les rubriques et les salaries en jeu ; en phrase :
/// le controle, l'action attendue, ce que vaut l'absence de correction), les parametres a prendre en paie, les ecarts
/// d'identite, les informations.
fn neores_lu(crm: &Neores) -> Lecture {
    let mut l = Lecture::nouvelle(match lu(&crm.libelle) {
        Some(t) => t.to_string(),
        None => "Compte rendu NEOReS".to_string(),
    });
    l.organisme = lu(&crm.organisme).map(String::from);
    if let Some(pourquoi) = crm.declencheur.map(DeclencheurNeores::libelle) {
        l.phrases.push(format!("{}{}.", majuscule(pourquoi), morceau(" (compte rendu ", lu(&crm.code), ")")));
    }
    if crm.remplace {
        l.phrases.push("Ce compte rendu annule et remplace un compte rendu précédent de l'organisme.".into());
    }
    if crm.essai_reel == Some(Mode::Test) {
        l.phrases.push("Il répond à un envoi d'essai (test).".into());
    }
    if let Some(debut) = crm.debut {
        l.phrases.push(match crm.fin.filter(|f| *f != debut) {
            None => format!("Période : {}.", debut.jj_mm_aaaa()),
            Some(fin) => format!("Période : du {} au {}.", debut.jj_mm_aaaa(), fin.jj_mm_aaaa()),
        });
    }
    let metier = morceau(" (", lu(&crm.metier), ")");
    match crm.conformite {
        Some(Verdict::Ok) => l.phrases.push(format!("Aucun écart constaté sur les données analysées{}.", metier)),
        Some(Verdict::Ano) => l.phrases.push(format!("Des écarts ont été constatés sur les données analysées{} : chacun appelle une correction dans la paie, au plus tard dans la DSN suivante.", metier)),
        _ => {}
    }
    for a in &crm.actions {
        let mut rubriques: Vec<String> = Vec::new();
        let mut salaries: Vec<String> = Vec::new();
        let mut precisions: Vec<String> = Vec::new();
        for d in &a.details {
            if let Some(atypie) = lu(&d.atypie) {
                precisions.push(atypie.trim_end_matches('.').to_string());
            }
            for i in &d.individus {
                let qui = joint([lu(&i.identite.nom), lu(&i.identite.prenoms)], " ");
                let q = match (qui, lu(&i.contrat)) {
                    (Some(q), Some(c)) => Some(format!("{} (contrat {})", q, c)),
                    (Some(q), None) => Some(q),
                    (None, Some(c)) => Some(format!("(contrat {})", c)),
                    (None, None) => None,
                };
                if let Some(q) = q.filter(|q| !salaries.contains(q)) {
                    salaries.push(q);
                }
            }
            for x in &d.donnees {
                let r = lu(&x.rubrique);
                if let Some(r) = r.filter(|r| !rubriques.iter().any(|x| x == r)) {
                    rubriques.push(r.to_string());
                }
                let mut v = Vec::new();
                if let Some(t) = lu(&x.declaree) {
                    v.push(format!("déclaré « {} »", t));
                }
                if let Some(t) = lu(&x.attendue) {
                    v.push(format!("attendu « {} »", t));
                }
                if !x.acceptees.is_empty() {
                    v.push(format!("valeurs acceptées : {}", x.acceptees.join(", ")));
                }
                if let Some(t) = x.resultat {
                    v.push(t.libelle().to_string());
                }
                if let (false, Some(r)) = (v.is_empty(), r) {
                    precisions.push(format!("{} : {}", r, v.join(", ")));
                }
            }
            if let Some(t) = d.substituable {
                precisions.push(t.libelle().to_string());
            }
        }
        let message = joint([lu(&a.libelle), a.resultat.map(ResultatDuControleNeores::libelle)], " — ");
        // Un ecart a corriger (types 01 a 03, ou un resultat de controle) se range parmi les anomalies ; un parametre a
        // prendre (04, 05) n'en est pas une : il se dit en phrase, avec sa valeur (`RO.B008`, plus bas).
        let parametre = matches!(a.type_action, Some(TypeDActionNeores::PriseEnCompteDUnParametre | TypeDActionNeores::RegularisationDUnParametre)) && a.resultat.is_none();
        if !parametre {
            let nombre = lu(&a.individus).map(String::from);
            l.anomalies.push(Anomalie {
                code: lu(&a.code).map(String::from),
                categorie: a.type_action.map(|t| t.libelle().to_string()),
                message: message.clone(),
                rubrique: joint(rubriques.iter().map(|r| Some(r.as_str())), ", "),
                ligne: None,
                fois: fois(&nombre),
                nombre,
                salarie: joint(salaries.iter().map(|s| Some(s.as_str())), ", "),
            });
        } else if let Some(m) = &message {
            l.phrases.push(format!("{}{}.", morceau("", a.type_action.map(|t| majuscule(t.libelle())).as_deref(), " : "), m));
        }
        let tete = morceau("", lu(&a.code), " — ");
        if let Some(c) = lu(&a.controle) {
            l.phrases.push(format!("{}Contrôle : {}", tete, c));
        }
        if !precisions.is_empty() {
            l.phrases.push(format!("{}Détail : {}.", tete, precisions.join(" ; ")));
        }
        if let Some(t) = lu(&a.action) {
            l.phrases.push(format!("{}Action attendue : {}", tete, t));
        }
        for (v, quoi) in [
            (lu(&a.consequences), "Sans correction"),
            (a.substituable.map(SubstituableNeores::libelle), "Substitution"),
            (lu(&a.rappel), "Avant correction par l'organisme"),
            (lu(&a.exception), "Cas d'exception"),
            (lu(&a.reference), "Référence"),
            (lu(&a.aide), "Aide"),
        ] {
            if let Some(v) = v {
                l.phrases.push(format!("{}{} : {}", tete, quoi, v));
            }
        }
    }
    for p in &crm.parametres {
        let quoi = match p.type_parametre {
            Some(t) => format!("{} ({})", t.libelle(), t),
            None => "Paramètre".to_string(),
        };
        // Sans jour d'effet, la phrase ne dit pas de periode.
        let periode: String = p
            .effet
            .map(|e| match p.fin {
                Some(f) => format!(", du {} au {}", e.jj_mm_aaaa(), f.jj_mm_aaaa()),
                None => format!(", à partir du {}", e.jj_mm_aaaa()),
            })
            .into_iter()
            .collect();
        let calcul = morceau(" (calculé le ", p.calcule_le.map(|j| j.jour_de_paris().jj_mm_aaaa()).as_deref(), ")");
        l.phrases.push(format!("{}{}{}{}{}.", majuscule(&quoi), morceau(" : ", lu(&p.valeur), ""), periode, morceau(", rubrique ", lu(&p.rubrique), ""), calcul));
    }
    // Chaque type de parametre de la table est un effectif du compte rendu 118 (`TypeDeParametreNeores`).
    if crm.parametres.iter().any(|x| x.type_parametre.is_some()) {
        // Repris dans `config/effectifs.json` (`envois::releve_retours::ecrire_effectifs`) : le fichier ne se dit pas a l'ecran.
        l.phrases.push("Ces effectifs sont repris d'eux-mêmes à chaque relevé des retours : ce sont eux qui décident des seuils de cotisation.".into());
    }
    for i in &crm.identites {
        let (d, rf) = (&i.declaree, &i.reference);
        let declare = joint([lu(&d.nom), lu(&d.prenoms)], " ");
        let reference = joint([lu(&rf.nom), lu(&rf.prenoms)], " ");
        fn differe<'a>(reference: &'a Option<String>, declare: &Option<String>) -> Option<&'a str> {
            lu(reference).filter(|r| Some(*r) != lu(declare))
        }
        let mut ecarts = Vec::new();
        if let Some(r) = differe(&rf.nom, &d.nom) {
            ecarts.push(format!("nom de référence « {} »", r));
        }
        if let Some(r) = differe(&rf.prenoms, &d.prenoms) {
            ecarts.push(format!("prénom de référence « {} »", r));
        }
        if let Some(r) = rf.naissance.filter(|r| d.naissance != Some(*r)) {
            ecarts.push(format!("née ou né le {} selon le répertoire{}", r.jj_mm_aaaa(), morceau(" (déclaré : ", d.naissance.map(|n| n.jj_mm_aaaa()).as_deref(), ")")));
        }
        if let Some(r) = rf.nir.as_ref().filter(|r| d.nir.as_ref() != Some(*r)) {
            let declare = match (&d.nir, &d.ntt) {
                (Some(n), _) => format!(" (déclaré : {})", n),
                (None, Some(t)) => format!(" (NTT déclaré : {})", t),
                (None, None) => String::new(),
            };
            ecarts.push(format!("NIR de référence {}{}", r, declare));
        }
        let qui = morceau(" : ", declare.or(reference).as_deref(), "");
        let quoi = if ecarts.is_empty() { "à vérifier".to_string() } else { ecarts.join(", ") };
        l.phrases.push(format!("Identité en écart avec le répertoire national (SNGI){} — {}. La fiche du salarié est à corriger avec l'identité de référence.", qui, quoi));
    }
    for i in &crm.informations {
        let qui: Vec<String> = i.individus.iter().filter_map(|x| joint([lu(&x.identite.nom), lu(&x.identite.prenoms)], " ")).collect();
        let qui = (!qui.is_empty()).then(|| qui.join(", "));
        l.phrases.push(format!(
            "Information{}{}{}{}{}.",
            morceau(" ", lu(&i.code), ""),
            morceau(" : ", joint([lu(&i.libelle), lu(&i.information)], " — ").as_deref(), ""),
            morceau(", n° ", lu(&i.numero), ""),
            morceau(" (", qui.as_deref(), ")"),
            morceau(" — ", lu(&i.aide), "")
        ));
    }
    l
}

/// Un compte rendu d'organisme complementaire (`retours::lire_crm_oc`, d'apres la specification et le schema CRM DSN
/// OC P3 V1.1.4, `atelier/reference/sources/gip-mds-api-dsn/ctip-crm-dsn-oc-p3-v1.1.4-*`), dit en phrases : l'organisme
/// qui l'a produit, le code retour global, son complement, les mandats SEPA a creer, le contact ; chaque retour metier en
/// anomalie (code, libelle, valeurs, rubrique, salarie).
fn crm_oc_lu(crm: &CrmOc) -> Lecture {
    let mut l = Lecture::nouvelle(match crm.type_crm {
        Some(TypeDeCrmOc::Traitement) => "Compte rendu de traitement (CRT)",
        Some(TypeDeCrmOc::Complet) => "Compte rendu complet (CRC)",
        None => "Compte rendu de l'organisme complémentaire",
    });
    if crm.essai_reel == Some(Mode::Test) {
        l.phrases.push("Il répond à un envoi d'essai (test).".into());
    }
    for d in &crm.declarations {
        if let Some(p) = lu(&d.producteur) {
            l.organisme = Some(p.to_string());
        }
        let organisme = joint([lu(&d.producteur), d.code_producteur.as_ref().map(IdentifiantDOrganisme::as_str)], ", code ");
        let retour = match d.code_retour {
            Some(g) => g.libelle(),
            None => "sans code retour",
        };
        l.phrases.push(format!(
            "{}{}{} : {}.",
            nature_dsn(d.nature_declaration, d.type_declaration),
            morceau(" de ", d.mois.map(|m| m.to_string()).as_deref(), ""),
            morceau(", vue par ", organisme.as_deref(), ""),
            retour
        ));
        if let Some(c) = lu(&d.complement) {
            l.phrases.push(c.to_string());
        }
        let compte = |n: &Option<usize>, un: &str, plusieurs: &str| -> Option<String> {
            n.filter(|n| *n != 0).map(|n| format!("{} {}", n, if n == 1 { un } else { plusieurs }))
        };
        let comptes: Vec<String> = [
            compte(&d.erreurs, "erreur", "erreurs"),
            compte(&d.critiques, "erreur critique", "erreurs critiques"),
            compte(&d.affiliations, "affiliation à prendre en compte", "affiliations à prendre en compte"),
            compte(&d.radiations, "radiation prise en compte", "radiations prises en compte"),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !comptes.is_empty() {
            l.phrases.push(format!("{}.", comptes.join(", ")));
        }
        for m in &d.mandats {
            let ou = match (m.net_entreprises, &m.url) {
                (true, _) => "à créer sur net-entreprises (module Mandat)".to_string(),
                (false, None) => "à créer auprès de l'organisme".to_string(),
                (false, Some(u)) => format!("à créer sur le site de l'organisme : {}", u),
            };
            l.phrases.push(format!("Pas de mandat de prélèvement SEPA{} : {}.", morceau(" pour le compte ", m.iban.as_deref(), ""), ou));
        }
        if let Some(contact) = joint([lu(&d.contact), lu(&d.courriel), lu(&d.telephone)], ", ") {
            l.phrases.push(format!("Contact chez l'organisme : {}.", contact));
        }
        for r in &d.retours {
            let genre = lu(&r.code).and_then(GenreDeRetourOc::du_code);
            let mut message: Vec<String> = lu(&r.libelle).into_iter().chain(lu(&r.description)).map(String::from).collect();
            if let Some(v) = joint([lu(&r.valeur), lu(&r.libelle_valeur).map(|x| format!("({})", x)).as_deref()], " ") {
                message.push(format!("déclaré « {} »", v));
            }
            if let Some(c) = joint([lu(&r.corrigee), lu(&r.libelle_corrigee).map(|x| format!("({})", x)).as_deref()], " ") {
                message.push(format!("{} « {} »", if genre == Some(GenreDeRetourOc::Information) { "pris en compte" } else { "attendu" }, c));
            }
            if let Some(e) = r.date_evenement {
                message.push(format!("événement du {}", e.jj_mm_aaaa()));
            }
            let nombre = r.nombre.map(|n| n.to_string());
            l.anomalies.push(Anomalie {
                code: lu(&r.code).map(String::from),
                categorie: joint([genre.map(GenreDeRetourOc::mot), r.criticite.map(CriticiteOc::libelle)], ", "),
                message: joint(message.iter().map(|m| Some(m.as_str())), " — "),
                rubrique: joint([lu(&r.rubrique), lu(&r.libelle_rubrique).map(|x| format!("({})", x)).as_deref()], " "),
                ligne: None,
                fois: fois(&nombre),
                nombre,
                salarie: lu(&r.salarie).map(String::from),
            });
        }
    }
    l
}

/// La piece archivee d'un retour : aucune, illisible (le disque le dit), ou lue.
enum PieceDuRetour {
    Aucune,
    Illisible(String),
    Lue(PathBuf, Lecture),
}

/// UN MANDAT SEPA A ACQUITTER, dit : l'organisme qui l'attend, quand l'annonce gardee le nomme ; ce qu'il en dit ; et
/// l'adresse ou il s'acquitte, quand le retour la porte.
///
/// Mandat SEPA à acquitter, dit sous son retour dans l'Historique : nature 90 au statut KO, guide de l'API DSN v6.9, §
/// 5.17.1) : l'organisme qui l'attend, ce qui s'en dit, l'adresse où il s'acquitte, lue dans l'annonce que le journal
/// des vus garde (`envois::releve_retours::mandat_a_acquitter`.
struct MandatDit {
    organisme: Option<String>,
    phrases: Vec<String>,
    adresse: Option<socle::adresse::Url>,
}

/// Le mandat a acquitter du retour de nature 90 au statut KO du flux `flux`, publie a `publication`, tel que le journal
/// des vus le garde (`envois::releve_retours::mandat_a_acquitter`) : le guide de l'API DSN v6.9, § 5.17.1
/// (`atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.9-20260904.txt`, l. 4389-4392) :
/// « le déclarant doit se connecter à Net-entreprises et accéder au module mandat », « En mode API, l'URL renseignée dans
/// le retour est celle d'acquittement du mandat ». L'organisme se nomme par son OPS dans la table livree des organismes,
/// par son OPS hors d'elle, et, sans annonce gardee, comme la nature le dit (`de_la_nature`). Un journal des vus qui ne
/// se lit pas se dit, sans fermer l'Historique.
fn mandat_dit(racine: &Path, flux: Option<&IdDeFlux>, publication: Option<Moment>, de_la_nature: Option<&str>) -> R<MandatDit> {
    let (annonce, illisible) = match envois::releve_retours::mandat_a_acquitter(racine, flux, publication) {
        Ok(a) => (a, None),
        Err(m) => (None, Some(format!("Le journal des retours vus ne se lit pas sur ce poste : {}", m.phrase))),
    };
    let organisme = match annonce.as_ref().and_then(|a| a.ops.as_ref()) {
        Some(ops) => Some(match droit::organismes::base()?.versement(ops) {
            Some(v) => v.nom.clone(),
            None => format!("l'organisme {}", ops),
        }),
        None => None,
    };
    let qui = organisme.as_deref().or(de_la_nature);
    let mut phrases = vec![match qui {
        Some(q) => format!("Mandat de prélèvement à acquitter — {} attend que vous acquittiez son mandat SEPA sur net-entreprises.", q),
        None => "Mandat de prélèvement à acquitter — acquittez-le sur net-entreprises.".to_string(),
    }];
    phrases.extend(illisible);
    Ok(MandatDit { organisme, phrases, adresse: annonce.and_then(|a| a.url) })
}

/// Un retour d'une ligne du journal, lu.
fn retour_lu(racine: &Path, ligne: &Ligne, r: &envois::journal::RetourOrganisme) -> R<RetourLu> {
    let canal = CanalDesRetours::de_l_acte(ligne.acte());
    let nature = r.nature_retour;
    let statut = r.statut;
    let publication = r.publication;
    let flux = ligne.flux();
    let (organisme, format) = match canal {
        CanalDesRetours::Dpae => (Some("l'Urssaf (DPAE)"), None),
        CanalDesRetours::Dsn => (nature.organisme(), nature.format()),
    };
    let libelle = match dit(&r.libelle) {
        Some(l) => l.to_string(),
        None => nature.libelle_dit(),
    };
    let piece = match (flux, publication) {
        (None, None) => PieceDuRetour::Aucune,
        _ => match piece_du_retour(racine, canal, flux, nature, publication) {
            Ok(None) => PieceDuRetour::Aucune,
            Ok(Some(p)) => match disque::fichiers::octets(&p) {
                Ok(o) => {
                    let mut l = lire_piece(&o, canal, nature, format);
                    // UN SIGNALEMENT REFUSE B1-208-10 : la conduite a tenir se lit sous son bilan, comme le releve la dit
                    // (`envois::ordre_signalements::conduite_b1_208_10`).
                    if canal == CanalDesRetours::Dsn && nature == NatureDuRetour::CertificatDeConformite {
                        match retours::declarations_du_bilan(&o) {
                            Ok(ds) => l.phrases.extend(ds.iter().filter_map(|d| envois::ordre_signalements::conduite_b1_208_10(d, flux))),
                            Err(m) => l.phrases.push(format!("La conduite à tenir ne se lit pas de ce bilan : {}", m.phrase)),
                        }
                    }
                    PieceDuRetour::Lue(p, l)
                }
                Err(e) => PieceDuRetour::Illisible(format!("la pièce archivée ne se lit pas ({:?})", e.kind())),
            },
            Err(m) => PieceDuRetour::Illisible(m.phrase),
        },
    };
    let mut phrases: Vec<String> = Vec::new();
    // Un mandat a acquitter : son KO veut dire « a acquitter » (guide de l'API DSN v6.9, § 5.17.1), il se dit a sa place.
    let mandat = match (canal, nature, statut) {
        (CanalDesRetours::Dsn, NatureDuRetour::MandatAAcquitter, Some(StatutDuRetour::Ko)) => Some(mandat_dit(racine, flux, publication, organisme)?),
        _ => None,
    };
    let lu_verdict = match &piece {
        PieceDuRetour::Lue(_, l) => l.verdict,
        _ => None,
    };
    match (lu_verdict, statut) {
        _ if mandat.is_some() => phrases.extend(mandat.iter().flat_map(|m| m.phrases.iter().cloned())),
        (Some(v), Some(s)) if s.verdict() != Some(v) => {
            let sans_anomalie = matches!(&piece, PieceDuRetour::Lue(_, l) if l.anomalies.is_empty());
            let dit_la_piece = match (v, StatutDuRetour::du_verdict(v).phrase()) {
                (Verdict::Ok, _) if sans_anomalie => "aucune anomalie",
                (_, Some(p)) => p,
                (autre, None) => autre.code(),
            };
            phrases.push(format!("Publié au statut {}, mais la pièce dit : {} ({}).", s, dit_la_piece, v.code()));
        }
        (_, Some(s)) => {
            if let Some(p) = s.phrase() {
                phrases.push(format!("Statut {} : {}.", s, p));
            }
        }
        (_, None) => {}
    }
    let (titre, anomalies, traduite, lu_organisme, chemin) = match piece {
        PieceDuRetour::Lue(p, l) => {
            phrases.extend(l.phrases);
            (Some(l.titre), l.anomalies, l.traduite, l.organisme, Some(p))
        }
        sans => {
            // Sans piece lue : ce que le releve en a lu quand il l'a rattachee (`journal.rattacher_retours`), et rien d'autre.
            if let PieceDuRetour::Illisible(m) = &sans {
                phrases.push(format!("La pièce de ce retour ne se lit pas sur ce poste : {} ; ce qui est dit ici vient du relevé.", m));
            } else if format == Some(retours::FormatDuRetour::Aucun) {
                phrases.push("Un retour sans document à télécharger.".into());
            } else if flux.is_some_and(IdDeFlux::est_fictif) {
                // Le retour d'un depot joue par une compagnie fictive (`envois::releve_retours::rattacher_simulation`, qui
                // le reconnait a son flux) : le bilan est joue sans piece ; seule l'AER (nature 46) a la sienne, fabriquee
                // (`aer_fictive`).
                phrases.push("Compagnie fictive : ce retour est joué par le logiciel, sans pièce d'organisme.".into());
            } else {
                phrases.push("La pièce de ce retour n'est pas archivée sur ce poste : ce qui est dit ici vient du relevé.".into());
            }
            let anomalies: Vec<Anomalie> = r.anomalies().into_iter().flatten().map(|a| Anomalie::du_message(a)).collect();
            for d in r.personnes().into_iter().flatten() {
                let etat = match d.etat {
                    EtatDeLaDpae::Enregistree { .. } => "enregistrée".to_string(),
                    EtatDeLaDpae::DejaExistante { .. } => "déjà enregistrée auparavant".into(),
                    EtatDeLaDpae::Refusee { .. } => format!("refusée : {}", d.libelle),
                };
                phrases.push(format!("{} : {}.", joint([lu(&d.nom), lu(&d.prenom)], " ").into_iter().collect::<String>(), etat));
            }
            (None, anomalies, false, None, None)
        }
    };
    // L'organisme que la piece nomme, ou celui qui attend un mandat, passe devant celui de la nature (« l'organisme
    // complementaire » : lequel).
    let organisme = lu_organisme.or(mandat.as_ref().and_then(|m| m.organisme.clone())).or(organisme.map(String::from));
    let acquitter = mandat.and_then(|m| m.adresse);
    let verdict = lu_verdict.or(r.verdict());
    // Sa pastille : celle du verdict (`Verdict::a_l_ecran`) ; un statut qui n'est pas un verdict (« EN COURS ») est une
    // information.
    let pastille = match (verdict, statut) {
        (Some(v), _) => Some(Pastille::de(v.a_l_ecran(), v.code())),
        (None, Some(s)) => Some(Pastille::de(
            match s.verdict() {
                Some(v) => v.a_l_ecran(),
                None => socle::ecran::EtatDEcran::Information,
            },
            s.code(),
        )),
        (None, None) => None,
    };
    let titre_dit = match titre.as_deref().and_then(dit) {
        Some(t) => t.to_string(),
        None => libelle.clone(),
    };
    // Le titre dit deja le libelle quand la piece n'a pas le sien.
    let nature_dit = if titre_dit == libelle { format!("Nature {}", nature) } else { format!("Nature {} : {}", nature, libelle) };
    let quand = publication;
    Ok(RetourLu {
        titre: titre_dit.clone(),
        quand,
        phrases,
        pastille,
        piece: chemin.map(|p| CheminRelatif::sous(racine, &p)).transpose()?,
        acquitter,
        organisme: Some(RetourDOrganisme {
            titre_dit,
            nature_dit,
            quand_dit: quand.map(Moment::dit),
            nature_retour: nature,
            libelle,
            organisme,
            statut,
            verdict,
            anomalies,
            traduite,
        }),
    })
}

// ------------------------------------------------------------------ dpae-partie

crate::declaration::charge! {
    /// La charge de `dpae-partie` : le mois de la boite des DPAE, et l'embauche (son salarie, son contrat).
    ///
    /// Ce qui est parti pour la DPAE d'une embauche : `dpae-partie`) : chaque dépôt qui la porte, test et réel, son
    /// fichier et ses retours ; une pièce envoyée ou reçue, qui s'ouvre d'un clic ; `DpaePartie` ; `DepotParti` ;
    /// `PieceDeLaFrise`.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDpaePartie {
        pub(crate) mois: Mois = crate::declaration::legendes::MOIS,
        pub(crate) salarie: IdSalarie = crate::declaration::dit("Salarié", "la clé du salarié"),
        pub(crate) numero: engagement::numeros::NumeroContrat = crate::declaration::dit("Contrat", "le numéro du contrat"),
    }
}

/// CE QUI EST PARTI POUR LA DPAE D'UNE EMBAUCHE (`dpae-partie`) : chaque depot qui la porte, test et reel, du plus
/// ancien au plus recent, et ce qui en est revenu ; le geste qui redemande le taux de prelevement a la source du
/// salarie, et celui qui revient a la boite des DPAE.
#[derive(Debug, Serialize)]
pub(crate) struct DpaePartie {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranRendu<crate::fiches::ChargeDemanderTaux, droit::fiche::CaseDeFiche, crate::imprevus::ValeursDeDepart, crate::imprevus::ChoixDesCases>>,
}

/// LES DEPOTS `lignes`, tels qu'une frise les montre (`DepotParti`) : le plus ancien d'abord ; a la meme heure, le test
/// devant son reel. `titre` : ce que chacun s'appelle.
fn depots_partis<'a>(ctx: &Contexte, lignes: impl Iterator<Item = &'a Ligne>, titre: impl Fn(&Ligne) -> String) -> R<Vec<DepotParti>> {
    let mut depots = Vec::new();
    for l in lignes {
        // Le fichier parti s'ouvre par sa piece, dans les sorties de son mois ; une ligne sans mois n'en range aucune.
        let mut pieces: Vec<PieceDeLaFrise> = l.mois().zip(l.fichier()).map(|(mois, f)| piece_partie(&ctx.racine, Some("Envoyé :"), mois, f)).transpose()?.into_iter().collect();
        let mut retours: Vec<RetourLu> = l.retours_organisme().iter().map(|r| retour_lu(&ctx.racine, l, r)).collect::<R<_>>()?;
        retours.sort_by(|a, b| a.quand.cmp(&b.quand));
        pieces.extend(retours.into_iter().map(|r| PieceDeLaFrise {
            dit: Some(match r.quand {
                Some(q) => format!("Reçu le {} :", q.jour_de_paris().jj_mm()),
                None => "Reçu :".into(),
            }),
            nom: r.titre,
            ouvrir: None,
            chemin: r.piece,
            pastille: r.pastille,
        }));
        let d = DepotParti { titre: titre(l), jour: format!("le {}", l.quand().dit()), pastille: pastille_de_la_ligne(l), pieces };
        depots.push((l.quand(), l.mode(), d));
    }
    depots.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    Ok(depots.into_iter().map(|(_, _, d)| d).collect())
}

impl Dite for DpaePartie {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// UN DEPOT PARTI, dans la frise d'une DPAE, d'une DSN ou des documents d'un salarie : ce qu'il est, quand, sa pastille
/// (celle de l'Historique), et ses pieces : le fichier envoye, puis chaque piece recue en retour.
struct DepotParti {
    titre: String,
    jour: String,
    pastille: Pastille,
    pieces: Vec<PieceDeLaFrise>,
}

/// UNE PIECE DANS LA FRISE, envoyee ou recue : ce qu'elle est quand la frise mele les deux (« Envoyé : », « Reçu le
/// 27/11 : »), son nom, et ce qui l'ouvre : le geste qui retrouve un fichier parti (`ouvrir`), ou le chemin d'une piece
/// recue (`chemin`, relatif a la compagnie) ; aucun : elle n'a pas de fichier (le retour d'une compagnie fictive). La
/// pastille de ce qu'elle dit.
struct PieceDeLaFrise {
    dit: Option<String>,
    nom: String,
    ouvrir: Option<Action>,
    chemin: Option<CheminRelatif>,
    pastille: Option<Pastille>,
}

impl DepotParti {
    /// LE DEPOT, UN RANG DE LA BOITE : son titre, quand, sa pastille ; chaque piece nommee (« Envoyé : », « Reçu le
    /// 27/11 : », son nom, ce que dit sa pastille) et ce qui l'ouvre : le fichier parti, que `piece-partie` retrouve (une
    /// action) ; la piece recue (un fichier de la compagnie) ; aucun fichier (le retour d'une compagnie fictive) : elle se
    /// dit seulement.
    fn en_rang<C, V, X>(self) -> RangDeLEcran<C, V, X> {
        let mut dit = vec![self.jour];
        let (mut dossiers, mut actions) = (Vec::new(), Vec::new());
        for p in self.pieces {
            let nommee = p.dit.into_iter().chain(std::iter::once(p.nom)).collect::<Vec<_>>().join(" ");
            let nommee = match p.pastille {
                Some(x) => format!("{} — {}", nommee, x.mots),
                None => nommee,
            };
            match (p.ouvrir, p.chemin) {
                (Some(a), _) => actions.push(a),
                (None, Some(c)) => dossiers.push(DossierDuRang { dit: nommee, ..DossierDuRang::fichier(c, OUVRIR) }),
                (None, None) => dit.push(nommee),
            }
        }
        RangDeLEcran { pastille: Some(self.pastille), dossiers, actions, ..RangDeLEcran::dit(self.titre, dit) }
    }
}


/// Rien n'est parti : l'encart qui le dit, quand aucun depot n'est dans la frise.
fn rien_n_est_parti(depots: &[DepotParti]) -> Option<crate::Encart> {
    depots.is_empty().then(|| crate::Encart::de(socle::ecran::EtatDEcran::Information, "", "Rien n'est parti."))
}

/// Le fichier `f` parti de `mois`, dans la frise : son nom, et le geste qui l'ouvre : une DSN, une DPAE ou un
/// signalement dont le fichier est la se montre en clair (`fichier-de-la-declaration`, d'ou il s'ouvre aussi tel qu'il est) ;
/// une autre piece, ou une declaration dont le fichier manque, se retrouve dans les sorties du mois (`piece-partie`, qui
/// la refait).
fn piece_partie(racine: &std::path::Path, dit: Option<&str>, mois: Mois, f: &NomDeFichier) -> R<PieceDeLaFrise> {
    let nommee = dit.into_iter().chain(std::iter::once(f.texte())).collect::<Vec<_>>().join(" ");
    let ouvrir = match crate::depots::ChargeDuFichier::d_une_declaration(racine, mois, f)? {
        Some(charge) => crate::etapes::action(Route::FichierDeLaDeclaration, charge, None, nommee),
        None => crate::etapes::action(Route::PiecePartie, crate::documents::ChargePiecePartie { mois, fichier: f.clone() }, None, nommee),
    };
    Ok(PieceDeLaFrise { dit: dit.map(str::to_string), nom: f.to_string(), ouvrir: Some(ouvrir), chemin: None, pastille: None })
}

const REDEMANDER_LE_TAUX: Affiche = Affiche::new("Redemander son taux…");

/// `dpae-partie {mois, salarie, numero}` : lu au journal ; rien ne part.
fn dpae_partie(ctx: &Contexte, c: ChargeDpaePartie) -> R<DpaePartie> {
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;
    let la_sienne = |l: &Ligne| l.dpae().and_then(|e| e.detail.embauches.iter().find(|x| x.salarie == c.salarie && x.numero.as_ref() == Some(&c.numero)).map(|x| x.contrat.debut()));
    // Le jour d'embauche que ses DPAE ont declare ; rien n'est parti : le contrat se nomme par son numero.
    let embauche = lignes.iter().filter_map(la_sienne).last();
    let siennes = lignes.iter().filter(|l| la_sienne(l).is_some());
    let depots = depots_partis(ctx, siennes, |l| {
        match l.mode() {
            Mode::Test => "Déposée en test",
            Mode::Reel => "Déposée en réel",
        }
        .to_string()
    })?;
    let nom = ctx.nomme(&c.salarie);
    // Une demande du mot de passe qui ne se lit pas ne ferme pas la lecture : le geste n'est pas offert.
    let gestes = match crate::coffre::demande_d_un_acte(&ctx.racine, crate::fiches::GESTE_DEMANDER_TAUX) {
        Ok(demande) => {
            let charge = crate::fiches::ChargeDemanderTaux { salarie: c.salarie.clone(), mode: Mode::Reel };
            vec![GesteDeRoute::sans_cases(Route::DemanderTaux, charge, REDEMANDER_LE_TAUX).secondaire().exigeant(demande)]
        }
        Err(_) => Vec::new(),
    };
    let phrase = match depots.len() {
        0 => socle::phrase!("DPAE de {}, contrat {} : rien n'est parti.", nom, c.numero),
        n => socle::phrase!("DPAE de {}, contrat {} : {} dépôt{}.", nom, c.numero, n, plur(n, "", "s")),
    };
    let titre = match embauche {
        Some(j) => format!("DPAE — {}, embauche le {}", nom, j.jj_mm_aaaa()),
        None => format!("DPAE — {}, contrat {}", nom, c.numero),
    };
    let dernier = droit::pas::recus(ctx, &c.salarie)?.pop();
    let taux = RangDeLEcran {
        pastille: dernier.as_ref().map(|t| Pastille::de(socle::ecran::EtatDEcran::Fait, &format!("{} %", socle::texte::virgule(t.taux.taux())))),
        gestes,
        ..RangDeLEcran::dit("Taux de PAS".into(), vec![match &dernier {
            Some(t) => format!("reçu le {}", t.mis_a_disposition.jour_de_paris().jj_mm()),
            None => "pas encore reçu".into(),
        }])
    };
    let encarts = rien_n_est_parti(&depots).into_iter().collect();
    let rangs = depots.into_iter().map(DepotParti::en_rang).chain(std::iter::once(taux)).collect();
    let ecran = EcranRendu { encarts, rangs, ..EcranRendu::vide() };
    Ok(DpaePartie { phrase, boite: crate::ecran::EcranEnBoite { titre, fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran } })
}

// ------------------------------------------------------------------ dsn-partie

/// CE QUI EST PARTI POUR LA DSN D'UN MOIS (`dsn-partie`) : son echeance, son depot grise et pourquoi quand elle ne se
/// depose pas (`depot_grise`), et chaque declaration du mois partie (mensuelles, signalements), test et reel, avec ses retours.
///
/// Ce qui est parti pour la DSN d'un mois : `dsn-partie`) : son échéance, le jour où elle se dépose, chacun de ses
/// dépôts.
#[derive(Debug, Serialize)]
pub(crate) struct DsnPartie {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranRendu<Designation>>,
}

impl Dite for DsnPartie {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

const DEPOSER: Affiche = Affiche::new("Déposer la DSN…");

/// LE DEPOT DE LA DSN DE `mois`, GRISE quand elle ne se depose pas, et pourquoi : elle est deposee (dans chaque
/// etablissement), sa fenetre n'est pas ouverte, ou elle est passee (`Echeance::fenetre`). Aucun quand elle se depose :
/// c'est la case du mois qui ouvre le depot.
fn depot_grise(ctx: &Contexte, mois: Mois, echeance: &declarations::echeance_dsn::Echeance) -> R<Option<GesteDeRoute<Designation, SansCharge, SansCharge>>> {
    use declarations::echeance_dsn::FenetreDeDepot;
    let ent = ctx.entreprise_du_mois(mois);
    let etats = match ent.secondaires().is_empty() {
        true => vec![compagnie::etat_dsn::du_mois(ctx, mois, None)?],
        false => ent.nics()?.iter().map(|n| compagnie::etat_dsn::du_mois(ctx, mois, Some(n))).collect::<R<_>>()?,
    };
    let pourquoi = if etats.iter().all(|e| e.partie()) {
        "Elle est déposée.".to_string()
    } else {
        match echeance.fenetre(&ctx.aujourdhui)? {
            FenetreDeDepot::PasEncore => format!("Elle se dépose à partir du {}.", echeance.premier_depot()?.jj_mm_aaaa()),
            FenetreDeDepot::Fermee => format!("Elle ne se dépose plus : c'était jusqu'au {}.", echeance.dernier_depot()?.jj_mm_aaaa()),
            FenetreDeDepot::Ouverte | FenetreDeDepot::EnRetard => return Ok(None),
        }
    };
    let charge = Designation::du_mois(crate::depots::Quoi::Dsn, mois);
    Ok(Some(GesteDeRoute::avec_cases(Route::DepotApercu, charge, DEPOSER, Vec::new(), SansCharge {}, SansCharge {}).principal().grise(pourquoi)))
}

/// `dsn-partie {mois}` : lu au journal ; rien ne part.
fn dsn_partie(ctx: &Contexte, mois: Mois) -> R<DsnPartie> {
    let lignes = envois::journal::lire(&ctx.racine, None, Some(mois), None).map_err(|m| m.reclasser(Classe::Disque))?;
    let depots = depots_partis(ctx, lignes.iter().filter(|l| l.dsn().is_some()), |l| match l.mode() {
        Mode::Test => format!("{} — test", acte(ctx, l)),
        Mode::Reel => acte(ctx, l),
    })?;
    let information = |x: String| crate::Encart::de(socle::ecran::EtatDEcran::Information, "", x);
    // L'echeance lit des cases de la fiche Employeur (l'effectif, la premiere embauche) : quand l'une est a saisir de
    // nouveau, elle se tait et le dit, sur elle seule ; les depots, ecrits, se lisent.
    let (echeance, depot) = match ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::LaPaie, Some(mois.premier_jour()), None, None) {
        Ok(_) => {
            let e = declarations::echeance_dsn::de_la_compagnie(ctx, mois)?;
            (information(format!("Échéance : {}.", e.phrase())), depot_grise(ctx, mois, &e)?)
        }
        Err(attend) => (crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", attend.phrase.to_string()), None),
    };
    let encarts = std::iter::once(echeance).chain(rien_n_est_parti(&depots)).collect();
    let libelle = mois.libelle(socle::mois::Graphie::Accentuee);
    let phrase = match depots.len() {
        0 => socle::phrase!("DSN de {} : rien n'est parti.", libelle),
        n => socle::phrase!("DSN de {} : {} dépôt{}.", libelle, n, plur(n, "", "s")),
    };
    let ecran = EcranRendu { encarts, gestes: depot.into_iter().collect(), gestes_a_la_fin: true, rangs: depots.into_iter().map(DepotParti::en_rang).collect(), ..EcranRendu::vide() };
    Ok(DsnPartie { phrase, boite: crate::ecran::EcranEnBoite { titre: format!("DSN — {}", libelle), fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran } })
}

// ------------------------------------------------------------------ documents-partis

/// LES DOCUMENTS D'UN SALARIE PARTIS POUR UN MOIS (`documents-partis`) : chaque envoi qui les porte, imprimes ou par
/// courriel, premier envoi ou renvoi, du plus ancien au plus recent, avec chaque fichier parti ; le retour a la boite.
#[derive(Debug, Serialize)]
pub(crate) struct FriseDesDocuments {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranRendu<SansCharge>>,
}

impl Dite for FriseDesDocuments {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `documents-partis {mois, salarie}` : lu au journal ; rien ne part.
fn documents_partis(ctx: &Contexte, c: crate::etapes::ChargeDuSalarieDuMois) -> R<FriseDesDocuments> {
    let lignes = envois::journal::lire(&ctx.racine, None, Some(c.mois), None).map_err(|m| m.reclasser(Classe::Disque))?;
    let mut depots = Vec::new();
    for l in lignes.iter() {
        let Some(e) = l.documents() else { continue };
        let Some(servi) = e.detail.salaries.iter().find(|s| s.cle == c.salarie) else { continue };
        let titre = match (e.detail.remise, servi.renvoi) {
            (documents::ModeDeRemise::Courriel, false) => "Envoyés par courriel",
            (documents::ModeDeRemise::Courriel, true) => "Renvoyés par courriel",
            (documents::ModeDeRemise::Imprime, false) => "Imprimés",
            (documents::ModeDeRemise::Imprime, true) => "Réimprimés",
        };
        let pieces = servi.pieces.iter().map(|f| piece_partie(&ctx.racine, None, c.mois, f)).collect::<R<_>>()?;
        depots.push((l.quand(), DepotParti { titre: titre.into(), jour: format!("le {}", l.quand().dit()), pastille: pastille_de_la_ligne(l), pieces }));
    }
    depots.sort_by(|a, b| a.0.cmp(&b.0));
    let depots: Vec<DepotParti> = depots.into_iter().map(|(_, d)| d).collect();
    let nom = ctx.nomme(&c.salarie);
    let libelle = c.mois.libelle(socle::mois::Graphie::Accentuee);
    let phrase = match depots.len() {
        0 => socle::phrase!("Documents de {} pour {} : rien n'est parti.", nom, libelle),
        n => socle::phrase!("Documents de {} pour {} : {} envoi{}.", nom, libelle, n, plur(n, "", "s")),
    };
    let encarts = rien_n_est_parti(&depots).into_iter().collect();
    let ecran = EcranRendu { encarts, rangs: depots.into_iter().map(DepotParti::en_rang).collect(), ..EcranRendu::vide() };
    Ok(FriseDesDocuments { phrase, boite: crate::ecran::EcranEnBoite { titre: format!("Documents — {}, {}", nom, libelle), fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran } })
}

// ------------------------------------------------------------------ la route

/// `historique-mois {mois}`.
fn historique(ctx: &Contexte, le_mois: Mois) -> R<Historique> {
    // Les lignes du mois ; un signalement porte le mois de son evenement.
    let lignes = envois::journal::lire(&ctx.racine, None, Some(le_mois), None).map_err(|m| m.reclasser(Classe::Disque))?;
    let mut envois = Vec::new();
    for l in lignes.iter() {
        // Ce qui est revenu, sur la ligne de chaque envoi : un contrat signe, une fiche remplie (ou la demande abandonnee),
        // un retour d'organisme.
        let mut retours: Vec<RetourLu> = match l {
            Ligne::ContratSignature(e) => e.retours.iter().map(|r| revenu_lu(ctx, l, r)).collect::<R<_>>()?,
            Ligne::FicheDemande(e) => e
                .retours
                .iter()
                .map(|r| RetourLu {
                    titre: match (r.abandon, &r.salarie) {
                        (true, _) => "Demande abandonnée",
                        (false, Some(_)) => "Fiche reçue",
                        (false, None) => "Réponse sans nom lisible",
                    }
                    .to_string(),
                    quand: Some(r.quand),
                    phrases: Vec::new(),
                    pastille: None,
                    piece: None,
                    acquitter: None,
                    organisme: None,
                })
                .collect(),
            _ => l.retours_organisme().iter().map(|r| retour_lu(&ctx.racine, l, r)).collect::<R<_>>()?,
        };
        retours.sort_by(|a, b| a.quand.cmp(&b.quand));
        // Un depot attend ses retours par son flux (`journal.rattacher_retours`).
        envois.push(Envoi {
            acte: acte(ctx, l),
            mode: l.mode(),
            quand: l.quand(),
            identite: identite(ctx, l),
            pastille: pastille_de_la_ligne(l),
            resume: etats::resume(Some(l)),
            retours_dit: (l.flux().is_some() && retours.is_empty()).then_some("Aucun retour"),
            retours,
        });
    }
    // Le plus recent en premier : c'est le dernier envoi qu'on vient lire ; a la meme heure, le reel devant son test.
    envois.sort_by(|a, b| (&b.quand, b.mode).cmp(&(&a.quand, a.mode)));
    let documents = documents(ctx, le_mois, &lignes)?;
    let phrase = socle::phrase!("Historique de {} : {} documents, {} envois.", le_mois.libelle(socle::mois::Graphie::Accentuee), documents.len(), envois.len());
    // Rien a montrer se dit sous le titre de ce qui manque.
    let mut rangs: Vec<RangDuMois> = match documents.is_empty() {
        true => vec![RangDeLEcran::dit("Aucun document".to_string(), Vec::new()).dans(LES_DOCUMENTS)],
        false => documents.into_iter().map(Document::en_rang).collect(),
    };
    match envois.is_empty() {
        true => rangs.push(RangDeLEcran::dit("Rien n'est parti".to_string(), Vec::new()).dans(ENVOIS_ET_RETOURS)),
        false => rangs.extend(envois.into_iter().flat_map(Envoi::en_rangs)),
    }
    Ok(Historique { phrase, mois: le_mois, ecran: EcranRendu { rangs, ..EcranRendu::vide() } })
}
