//! Les routes des documents du mois : ce que la boite montre avant l'envoi (`envoi-apercu`), les envoyer par courriel
//! (`envoyer-documents`) ou les imprimer (`documents-imprimer`) ; l'un et l'autre sont un depart (bulletins et
//! certificats numerotes, une ligne au journal, la paie figee). Et ce que les envois partagent avec `contrats` et
//! `archives` : la boite qui envoie (`client_courriel`), les lectures de la charge.
//!
//! L'apercu ne fait que lire : il nomme les pieces dues a chacun, que l'envoi fabrique.
//!
//! Chaque charge et chaque reponse est une forme declaree ici, lue une fois (`Charge::lire`) ; l'horloge d'une
//! compagnie fictive appelle les memes fonctions, sur les memes formes.

use droit::fiche::Lue as _;
use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use compagnie::preuve::{verifier_preuve, Preuve};
use crate::catalogue::{Acte, Fiche, Refus, CASE_EXIGEE, ILLISIBLE, MANQUE, OPERATION};
use crate::declaration::{charge, dit, legendes, Legende};
use crate::catalogue::Route;
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::etapes::Moteur;
use compagnie::INTERFACE;
use socle::ecran::Pastille;
use droit::contexte::{Contexte, IdSalarie};
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use envois::courriel::{BoiteSimulee, Courriel};
use envois::envoi;
use envois::journal;
use envois::ligne_d_envoi::{en_liste, noter, noter_echec_d_envoi, par_courriel};
use socle::echec::{erreur, Classe, Echec};
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::mois::{Graphie, Mois};
use crate::catalogue::{Ecran, Place};

pub(crate) type R<T> = Result<T, Echec>;

/// De quoi ouvrir la boite : appele UNE fois par envoi. Les tests passent un faux client du trait `Courriel`, ou la
/// boite simulee ; une route ouvre la vraie (`client_courriel`).
pub(crate) type Ouvrir<'a> = &'a mut dyn FnMut() -> R<Box<dyn Courriel>>;

const SALARIES: Legende = dit("Salariés", "seulement ceux-ci (les clés de leurs fiches, parmi les rangs de envoi-apercu), ce qui leur est dû ; tous sinon").rendue();
const PAPIERS: Legende = dit("Papiers", "seulement ces papiers, tels que envoi-apercu les rend : [{salarie, papier}], papier : bulletin, certificat ou aer ; à la place de salaries");

socle::noms_fermes! {
    /// UN PAPIER DU MOIS D'UN SALARIE, dans l'ordre ou ils se lisent et s'impriment (`TOUTES`) : ceux que « Documents » envoie.
    PapierDuMois, "un papier du mois" {
        Bulletin = "bulletin" : "Bulletin de paie",
        Certificat = "certificat" : "Certificat Congés Spectacles",
        Aer = "aer" : "Attestation employeur (AER)",
    }
}

impl PapierDuMois {
    /// La sorte de piece qu'il est dans les sorties du mois.
    const fn piece(self) -> documents::PieceDuMois {
        match self {
            PapierDuMois::Bulletin => documents::PieceDuMois::Bulletin,
            PapierDuMois::Certificat => documents::PieceDuMois::CertificatCs,
            PapierDuMois::Aer => documents::PieceDuMois::Aer,
        }
    }

    /// Le nom de son fichier, pour le salarie `cle` et le mois `mois`.
    fn fichier(self, cle: &IdSalarie, mois: Mois) -> R<NomDeFichier> {
        envoi::nom_de_la_piece(self.piece(), cle, &mois.etiquette())
    }
}

/// UN PAPIER COCHE D'UN SALARIE (la case `papiers` d'un depart des documents).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PapierVoulu {
    pub(crate) salarie: IdSalarie,
    pub(crate) papier: PapierDuMois,
}

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for PapierVoulu {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Objet;
}

/// Les salaries qu'un depart choisit : ceux des papiers coches, ou ceux que `salaries` dit ; aucun : tous.
fn salaries_choisis(salaries: Option<Vec<IdSalarie>>, papiers: Option<&[PapierVoulu]>) -> R<Option<Vec<IdSalarie>>> {
    let choisis = match (salaries, papiers) {
        (Some(_), Some(_)) => return Err(refus("Dites les salariés, ou leurs papiers, pas les deux. Rien n'est parti.")),
        (salaries, None) => salaries,
        (None, Some(p)) => {
            let mut cles: Vec<IdSalarie> = Vec::new();
            for x in p {
                if !cles.contains(&x.salarie) {
                    cles.push(x.salarie.clone());
                }
            }
            Some(cles)
        }
    };
    match choisis {
        Some(l) if l.is_empty() => Err(refus(RIEN_DE_COCHE)),
        l => Ok(l),
    }
}

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::EnvoiApercu,
        geste: "Montrer les documents du mois de chaque salarié, et à qui ils partiraient.",
        charge: &ChargeEnvoiApercu::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "un écran qui s'ouvre en boîte, du mois, ou d'un salarié depuis sa carte (salarie : ses seules paies, ce qui empêche les autres ne l'empêche pas) : titre (le mois, et le nom du salarié d'une carte), fermer ; encarts (d'où partent les courriels ; ce qui empêche les documents de partir ; ce qui est mis de côté, l'adresse qui part, qui n'a pas de courriel ; une compagnie fictive ; comment la liste se lit) ; rangs, un par salarié du mois (titre : son nom ; dit : pour des documents corrigés, ce qui a changé ; ou pourquoi rien ne part encore ; papiers : un par papier, dit : son nom, ouvre : ce qui le montre, pastille : envoyé le, ou, pour une AER pas encore revenue, que la DSN est à envoyer d'abord ou qu'elle est partie, coche : sa case, cochee d'avance quand lui seul reste, part : papiers ; pastille : corrigés à renvoyer, dès le dernier jour de son travail du mois, ou en attente ; coche : la case de tous ses papiers, cle, cochee d'avance quand rien n'est parti ou que tout est corrigé, part : papiers ; aucune avant le dernier jour de son travail du mois, que dit son rang) ; gestes (les boutons du bas, sur les papiers cochés, leur case papiers remplie de leur part : imprimer, et envoyer par courriel quand la boîte est posée, principal, demande du mot de passe ; aucun tant que rien n'est prêt)",
        refus: &[MANQUE, ILLISIBLE, CASE_EXIGEE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::EnvoyerDocuments,
        geste: "Envoyer à chaque salarié ses documents du mois par courriel ; la paie se fige.",
        charge: &ChargeEnvoyerDocuments::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "phrase, titre (ce qui est parti), partis (les salariés servis), avertissements (ceux sans courriel, la boîte qui envoie)",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain au moment de l'envoi ; rien n'est écrit" },
            Refus { classe: Classe::AucunDocument, corriger: "valider un engagement du mois" },
            Refus { classe: Classe::BoiteAbsente, corriger: "poser la boîte courriel (Configuration, Mots de passe), ou imprimer" },
            OPERATION,
            CASE_EXIGEE,
        ],
        acte: Acte::Engage,
        phrase: 300,
        // `envoi-apercu` la rend en geste.
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::DocumentsImprimer,
        geste: "Imprimer les documents du mois, à remettre en main propre ; la paie se fige.",
        charge: &ChargeDocumentsImprimer::CHARGE,
        exemple: r#"{"mois":"2026-11","salaries":["SVOBODA"]}"#,
        rend: "phrase, fichier_ecrit (le PDF à imprimer, dans sorties/<mois>/envoi/ : son chemin, son adresse, qui se télécharge, son dossier, qui s'ouvre, et a_savoir : un salarié qui ne part pas encore, un mis de côté), salaries",
        refus: &[Refus { classe: Classe::AucunDocument, corriger: "valider un engagement du mois" }, OPERATION, CASE_EXIGEE],
        acte: Acte::Ecrit,
        phrase: 0,
        // `envoi-apercu` la rend en geste.
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::PiecePartie,
        geste: "Dire où est une pièce partie d'un mois, refaite à l'identique si elle manque.",
        charge: &ChargePiecePartie::CHARGE,
        exemple: r#"{"mois":"2026-11","fichier":"DPAE_Novembre2026.txt"}"#,
        rend: "a_regarder (la pièce, son chemin relatif à la compagnie, qui s'ouvre)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        // Le clic sur le nom de toute pièce partie, partout où elle se nomme (la frise, l'historique d'un mois, les contrats).
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::ApercuDuBulletin,
        geste: "Montrer le bulletin d'un salarié pour un mois, sans rien envoyer.",
        charge: &crate::etapes::ChargeDuSalarieDuMois::CHARGE,
        exemple: r#"{"mois":"2026-11","salarie":"SVOBODA"}"#,
        rend: "phrase ; la boîte : titre (le bulletin, son mois et son salarié), fermer, rangs (le PDF, marqué aperçu à la place du numéro, dans le dossier des aperçus, hors des sorties du mois, qui s'ouvre ou se télécharge ; aucun numéro pris, rien au journal, rien ne part), tableaux (le bulletin en clair de chaque paie, sous sa période quand il y en a plusieurs : ses lignes de rémunération, le brut, chaque cotisation sous la ligne du bulletin qui la porte avec sa base, ses taux et ses parts salarié et employeur, le texte qui fonde son taux dans son « i », les totaux, le net social, les remboursements, le net avant impôt, le net imposable, l'impôt prélevé et le net à payer, le total versé par l'employeur)",
        refus: &[Refus { classe: Classe::AucunDocument, corriger: "valider un engagement de ce salarié pour ce mois" }, MANQUE, ILLISIBLE, CASE_EXIGEE],
        acte: Acte::Lit,
        phrase: 0,
        // La carte d'un engagement valide la rend sur son carre Documents (`etapes::carres`).
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::ApercuDuCertificat,
        geste: "Montrer le certificat Congés Spectacles d'un salarié pour un mois, sans rien envoyer.",
        charge: &crate::etapes::ChargeDuSalarieDuMois::CHARGE,
        exemple: r#"{"mois":"2026-11","salarie":"SVOBODA"}"#,
        rend: "phrase ; la boîte : titre (le certificat, son mois et son salarié), fermer, rangs (le PDF, marqué aperçu à la place du numéro, dans le dossier des aperçus, qui s'ouvre ou se télécharge ; aucun numéro pris, rien au journal, rien ne part)",
        refus: &[Refus { classe: Classe::AucunDocument, corriger: "valider un engagement de ce salarié qui finit ce mois-ci" }, MANQUE, ILLISIBLE, CASE_EXIGEE],
        acte: Acte::Lit,
        phrase: 0,
        // Le clic sur le nom du certificat, dans la boite des documents.
        ecran: Ecran::Boite(Place::Paie),
    },
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    let compagnie = || variables_de_la_compagnie(&ctx.lu);
    match porte.route {
        Route::EnvoiApercu => en_json(envoi_apercu(ctx, &compagnie(), charge.lire()?)?),
        Route::EnvoyerDocuments => en_json(envoyer_documents(ctx, &compagnie(), charge.lire()?, charge.mot_de_passe(), &mut || client_courriel(ctx))?),
        Route::DocumentsImprimer => en_json(documents_imprimer(ctx, &compagnie(), charge.lire()?, INTERFACE)?),
        Route::PiecePartie => en_json(piece_partie(ctx, &compagnie(), charge.lire()?)?),
        Route::ApercuDuBulletin => en_json(apercu_du_bulletin(ctx, &compagnie(), charge.lire()?)?),
        Route::ApercuDuCertificat => en_json(apercu_du_certificat(ctx, &compagnie(), charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for ApercuEnvoi {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for DocumentsEnvoyes {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for DocumentsImprimes {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for PiecePartie {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for ApercuDUnPapier {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

// ------------------------------------------------------------------ les formes

charge! {
    /// La charge de `envoi-apercu` : le mois ; depuis une carte, son salarie (absent : tout le mois).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeEnvoiApercu {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) salarie: Option<IdSalarie> = dit("Salarié", "la clé du salarié d'une carte : ses seuls documents ; tout le mois sinon"),
    }
}

charge! {
    /// La charge de `documents-imprimer` (et de l'horloge d'une compagnie fictive, pour ceux qui n'ont pas de courriel) :
    /// le mois, les papiers coches, ou les salaries choisis (ni l'un ni l'autre : tous).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDocumentsImprimer {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) salaries: Option<Vec<IdSalarie>> = SALARIES,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) papiers: Option<Vec<PapierVoulu>> = PAPIERS,
    }
}

/// Ce que rend `documents-imprimer` : sa phrase, le PDF a imprimer tel que sa boite le propose (`fichier_ecrit` : le
/// telecharger, ou ouvrir son dossier, comme l'etat des virements, avec ce qu'il faut en savoir, dit une seule fois : un
/// salarie qui ne part pas encore, un mis de cote, ce que la fabrique a dit), les salaries servis.
#[derive(Debug, Serialize)]
pub(crate) struct DocumentsImprimes {
    phrase: Phrase,
    fichier_ecrit: socle::ecran::FichierEcrit,
    salaries: Vec<IdSalarie>,
}

/// Ce que rend `envoyer-documents` : sa phrase, le titre de ce qui est parti, les adresses servies, ce qui n'est pas
/// parti (pas de courriel) et la boite qui envoie.
#[derive(Debug, Serialize)]
pub(crate) struct DocumentsEnvoyes {
    phrase: Phrase,
    titre: &'static str,
    partis: Vec<droit::fiche::Courriel>,
    avertissements: Vec<String>,
}

charge! {
    /// La charge de `piece-partie` : le mois, et la piece telle que le journal la nomme (un nom ecrit ailleurs : la page,
    /// `moteur route`) ; l'Historique la rend dans le geste d'un document parti dont le fichier manque.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargePiecePartie {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(deserialize_with = "socle::fichiers::ecrit_ailleurs::nom")]
        pub(crate) fichier: NomDeFichier = dit("Pièce", "le nom de la pièce, tel que le journal le dit"),
    }
}

/// Ce que rend `piece-partie` : la piece a regarder (`a_regarder`, son chemin relatif a la compagnie : la page l'ouvre).
#[derive(Debug, Serialize)]
struct PiecePartie {
    phrase: Phrase,
    a_regarder: CheminRelatif,
}

/// Ce que rend `apercu-du-bulletin` : sa phrase, et la boite qui montre le bulletin : le PDF (qui s'ouvre ou se telecharge),
/// puis le bulletin en clair de chaque paie (`bulletin_en_clair`).
///
/// Bulletin d'une paie validée, regardé sans rien envoyer : `apercu-du-bulletin`) : ce que la route rend, sa phrase et
/// sa boîte, le PDF écrit, sans numéro (« aperçu »), dans le dossier des aperçus, puis le bulletin en clair de chaque
/// paie.
#[derive(Debug, Serialize)]
struct ApercuDUnPapier {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<crate::ecran::EcranRendu<crate::SansCharge>>,
}

/// Un message de l'apercu : a qui, ses papiers, et, pour un renvoi de documents corriges, sa pastille et ce qui a change. Il
/// se montre en rang de la boite (`en_rang`).
struct MessageVu {
    cle: IdSalarie,
    nom: String,
    /// Ses papiers, un par ligne, dans leur ordre.
    papiers: Vec<PapierDuSalarie>,
    /// Ceux qui peuvent partir : la part de sa grande case.
    choisissables: Vec<PapierDuMois>,
    /// Ce qui reste a lui envoyer d'un envoi deja fait (`Choix::restes`) : coches d'avance, chacun sa case.
    restent: Vec<PapierDuMois>,
    /// Tout est a envoyer : rien n'est parti, ou tout est corrige.
    tout: bool,
    renvoi: bool,
    /// Ce que ni ses cases ni le bouton ne disent : corriges, en attente, ne repartent pas ; rien d'autre.
    pastille: Option<Pastille>,
    /// Ce qu'ouvre sa pastille : ce qui est parti pour lui ce mois-ci (`documents-partis`).
    pastille_ouvre: Option<crate::etapes::Action>,
    changements: Vec<String>,
    /// Ses documents sont partis et ce qui a change ne se lit pas (`Choix::empeches`) : la phrase de son refus. Rien
    /// ne repart pour lui ; sa case n'est pas cochee.
    empeche: Option<String>,
    /// Ses documents ne partent pas encore (`pas_encore`) : le jour des lequel ils partent, ou la raison de leur
    /// attente. Rien ne part pour lui avant ; sa case n'est pas cochable.
    attente: Option<AttenteDesDocuments>,
}

/// Un papier d'un salarie, tel que sa ligne le dit : lequel, ce qui le montre, et ce qu'il faut en savoir.
struct PapierDuSalarie {
    papier: PapierDuMois,
    ouvre: Option<crate::etapes::Action>,
    pastille: Option<Pastille>,
}

impl MessageVu {
    /// Rien ne l'empeche de partir maintenant.
    fn part(&self) -> bool {
        self.attente.is_none() && self.empeche.is_none()
    }

    /// Ses papiers se cochent un par un : il en a plusieurs, et ce ne sont pas des documents corriges (`ce_qui_part`).
    fn un_par_un(&self) -> bool {
        self.part() && !self.renvoi && self.choisissables.len() > 1
    }

    /// Ce que ses cases cochees d'avance font partir.
    fn coches(&self) -> Vec<PapierVoulu> {
        let papiers: &[PapierDuMois] = match (self.part(), self.tout) {
            (false, _) => &[],
            (true, true) => &self.choisissables,
            (true, false) => &self.restent,
        };
        papiers.iter().map(|p| self.voulu(*p)).collect()
    }

    fn voulu(&self, papier: PapierDuMois) -> PapierVoulu {
        PapierVoulu { salarie: self.cle.clone(), papier }
    }
}

/// Un depart des documents que la boite ouvre : imprimer, ou envoyer par courriel. Sa case `papiers` prend les papiers
/// coches des rangs (`PartDesDocuments`). Sa charge est celle des deux departs, `envoyer-documents` prenant de plus le mot
/// de passe a l'enveloppe.
type GesteDesDocuments = crate::imprevus::GesteDeRoute<ChargeDocumentsImprimer, PartDesDocuments, crate::SansCharge>;

/// CE QU'UNE CASE COCHEE AJOUTE A LA CHARGE D'UN DEPART DES DOCUMENTS (le nom de la case est celui de la charge).
#[derive(Debug, Clone, Default, Serialize)]
struct PartDesDocuments {
    papiers: Vec<PapierVoulu>,
}

const IMPRIMER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Imprimer");
/// Le bouton du courriel : « Envoyer » tant qu'il reste a envoyer, « Réenvoyer » quand tout est parti et a jour.
const ENVOYER_PAR_COURRIEL: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Envoyer par courriel");
const REENVOYER_PAR_COURRIEL: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Réenvoyer par courriel");

/// Ce que rend `envoi-apercu` : un ecran qui s'ouvre en boite, un rang par salarie du mois, ses papiers un par ligne ; les
/// departs ouverts (imprimer, envoyer par courriel) partent sur les papiers coches.
#[derive(Debug, Serialize)]
struct ApercuEnvoi {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranDesDocuments>,
}

type EcranDesDocuments = crate::ecran::EcranRendu<ChargeDocumentsImprimer, droit::fiche::CaseDeFiche, PartDesDocuments, crate::SansCharge>;
type RangDesDocuments = crate::ecran::RangDeLEcran<ChargeDocumentsImprimer, PartDesDocuments, crate::SansCharge>;

impl MessageVu {
    /// LE SALARIE, UN RANG DE LA BOITE : son nom ; ses papiers, un par ligne ; ce qui a change pour des documents corriges ; sa
    /// grande case, qui les fait tous partir, ou une case par papier (`ecran::CocheDuPapier`). Ce que ses cases et le bouton
    /// disent deja ne se redit pas.
    fn en_rang(self) -> R<RangDesDocuments> {
        use socle::liste::ListeFermee as _;
        let un_par_un = self.un_par_un();
        // La grande case, cochee : tout part. Vide, elle laisse la place aux petites, quand il y en a.
        let cochee = self.part() && (self.tout || (!un_par_un && !self.restent.is_empty()));
        let papiers = self
            .papiers
            .iter()
            .map(|p| {
                Ok(crate::ecran::PapierDuRang {
                    dit: p.papier.libelle()?.to_string(),
                    ouvre: p.ouvre.clone(),
                    pastille: p.pastille.clone(),
                    coche: (un_par_un && self.choisissables.contains(&p.papier))
                        .then(|| crate::ecran::CocheDuPapier { cochee: self.restent.contains(&p.papier), part: PartDesDocuments { papiers: vec![self.voulu(p.papier)] } }),
                })
            })
            .collect::<R<Vec<_>>>()?;
        let part = PartDesDocuments { papiers: self.choisissables.iter().map(|p| self.voulu(*p)).collect() };
        let coche = (self.part() && !self.choisissables.is_empty()).then(|| crate::ecran::CocheDuRang { cle: self.cle.to_string(), cochee, part, question: None });
        let mut dit: Vec<String> = Vec::new();
        if self.renvoi {
            dit.push("Ce qui a changé :".to_string());
            dit.extend(self.changements);
        }
        if let Some(phrase) = self.empeche {
            dit.push(format!("Ses documents corrigés ne partent pas, ce qui a changé ne se lit pas. {}", phrase));
        }
        // Son travail du mois n'est pas fini (ou une de ses paies ne dit pas son jour) : il n'a pas de case, rien ne part
        // pour lui.
        let mut remplir = None;
        if let Some(attente) = &self.attente {
            dit.push(format!("Ses documents {}.", attente.ses_documents()));
            if let AttenteDesDocuments::Retenus(e) = attente {
                remplir = crate::fiches::CaseARemplirVue::du_refus(e)?;
            }
        }
        Ok(RangDesDocuments { pastille: self.pastille, pastille_ouvre: self.pastille_ouvre, papiers, coche, remplir, ..RangDesDocuments::dit(self.nom, dit) })
    }
}

// ------------------------------------------------------------------ piece-partie

/// `piece-partie` : le chemin de la piece partie, refaite si son fichier manque (`depart::piece_partie`), relatif a la
/// compagnie (`sorties/<mois>/[envoi/]<fichier>`).
fn piece_partie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargePiecePartie) -> R<PiecePartie> {
    let chemin = crate::gestes::depart::piece_partie(ctx, compagnie, c.mois, &c.fichier)?;
    Ok(PiecePartie { phrase: Phrase::fixe("La pièce partie, telle qu'elle est partie."), a_regarder: chemin })
}

// ------------------------------------------------------------------ apercu-du-bulletin

/// `apercu-du-bulletin` : le bulletin du salarie pour le mois, fait depuis sa paie validee (`depart::bulletin_a_part`) ;
/// rien n'est numerote, note ni envoye. La boite le montre comme celle d'une declaration (`depots::fichier_de_la_declaration`) :
/// le fichier, puis ce qu'il dit en clair.
fn apercu_du_bulletin(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: crate::etapes::ChargeDuSalarieDuMois) -> R<ApercuDUnPapier> {
    let (pdf, tableaux) = crate::gestes::depart::bulletin_a_part(ctx, compagnie, c.mois, &c.salarie)?;
    apercu(ctx, &c, &pdf, "Bulletin", "Ouvrir le bulletin", tableaux)
}

/// `apercu-du-certificat` : le certificat Conges Spectacles du salarie pour le mois (`depart::certificat_a_part`).
fn apercu_du_certificat(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: crate::etapes::ChargeDuSalarieDuMois) -> R<ApercuDUnPapier> {
    let pdf = crate::gestes::depart::certificat_a_part(ctx, compagnie, c.mois, &c.salarie)?;
    apercu(ctx, &c, &pdf, "Certificat Congés Spectacles", "Ouvrir le certificat", Vec::new())
}

/// La boite d'un apercu : son fichier, puis ce qu'il dit en clair (`tableaux`).
fn apercu(ctx: &Contexte, c: &crate::etapes::ChargeDuSalarieDuMois, pdf: &Path, papier: &str, ouvrir: &'static str, tableaux: Vec<socle::ecran::TableauRendu>) -> R<ApercuDUnPapier> {
    let fichier = crate::ecran::DossierDuRang {
        dit: String::new(),
        ou: crate::ecran::OuEstLeDossier::document_du_mois(CheminRelatif::sous(&ctx.racine, pdf)?),
        ouvrir,
    };
    let ecran = crate::ecran::EcranRendu {
        rangs: vec![crate::ecran::RangDeLEcran { dossiers: vec![fichier], ..crate::ecran::RangDeLEcran::dit(String::new(), Vec::new()) }],
        tableaux,
        ..crate::ecran::EcranRendu::vide()
    };
    Ok(ApercuDUnPapier {
        phrase: socle::phrase!("{} {} de {}, en aperçu : rien ne part.", papier, socle::texte::de(&c.mois.libelle(Graphie::Accentuee)), ctx.nomme(&c.salarie)),
        boite: crate::ecran::EcranEnBoite {
            titre: format!("{} {} de {}", papier, socle::texte::de(&c.mois.libelle(Graphie::Accentuee)), ctx.nomme(&c.salarie)),
            fermer: crate::FERMER,
            se_ferme_apres_un_geste: false,
            ecran,
        },
    })
}

/// LE BULLETIN EN CLAIR DE LA PAIE `p` (`documents::bulletin::en_clair`), dans le tableau de la charte : chaque ligne, sa
/// base, le taux et le montant de la part salariale et de la part employeur ; dans le « i » d'une cotisation, le texte qui
/// fonde son taux (la source de sa rubrique dans la pile de la paie, `engagement::calcul::pile_de_la_paie`) ; dans celui de sa
/// base, ce qu'elle est (`engagement::base_dite`). `impot` :
/// l'impot sur le revenu de la paie (aucun : elle se dit avant l'impot) ; `titre` : la partie qui le titre, a plusieurs
/// paies. La boite d'un bulletin (`apercu-du-bulletin`) et le simulateur (`simuler-une-paie`) le montrent.
pub(crate) fn bulletin_en_clair(ctx: &Contexte, p: &engagement::calcul::Paie, impot: Option<documents::bulletin::ImpotDuBulletin>, titre: Option<String>) -> R<socle::ecran::TableauRendu> {
    use documents::bulletin::{RangeeDuBulletin, RangeeDuDetail, SorteDeMontantDuBulletin};
    use socle::ecran::{ColonneRendue, RangeeRendue, SorteDeRangee};
    use socle::grandeurs::Montant;
    let pile = engagement::calcul::pile_de_la_paie(ctx, p)?;
    let annee = p.engagement.periode_payee()?.fin().annee();
    let du_contrat = engagement::calcul::garanties_de_prevoyance(ctx, p)?.into_iter().chain([droit::forme_bareme::MUTUELLE]).collect::<Vec<_>>();
    let euros = |m: Montant| (!m.est_nul()).then(|| socle::texte::euros(m));
    let taux = |t: socle::grandeurs::Taux| format!("{} %", socle::texte::taux_au_millieme(t));
    let colonnes = vec![
        ColonneRendue::de_texte("Ligne"),
        ColonneRendue::de_nombres("Base"),
        ColonneRendue::de_nombres("Taux salarié"),
        ColonneRendue::de_nombres("Part salarié"),
        ColonneRendue::de_nombres("Taux employeur"),
        ColonneRendue::de_nombres("Part employeur"),
    ];
    // Une ligne de cotisation : base et taux ne se disent pas la ou le bareme les masque, comme au bulletin.
    let cotisation = |l: &engagement::calcul::LigneCotisation| {
        let (base, ts, tp) = if l.masquer_base_et_taux {
            (None, None, None)
        } else {
            let base = match l.base {
                engagement::calcul::BaseDeCotisation::Montant(m) => socle::texte::euros(m),
                engagement::calcul::BaseDeCotisation::Heures(h) => format!("{} h", socle::texte::chiffres_d_heures(h)),
            };
            (Some(base), l.taux_sal.map(taux), l.taux_pat.map(taux))
        };
        RangeeRendue::de(SorteDeRangee::Detail, vec![Some(l.libelle.clone()), base, ts, euros(l.montant_sal), tp, euros(l.montant_pat)])
    };
    // Ce qui fonde un taux l'annee de la paie, tel qu'une compagnie de sa convention le lit (`Fondement::pour_la_convention`) ; le passage d'une
    // autre convention se dit tel.
    let ce_qui_fonde = |f: &droit::source::Fondement| {
        let lus = f.pour_la_convention(ctx.entreprise.idcc.dite());
        let textes = droit::source::Source::de_l_annee(lus.sources(), annee).iter().map(|s| s.recopie()).collect::<Vec<_>>().join("\n");
        match lus {
            droit::source::PassagesLus::SesTextes(_) => textes,
            droit::source::PassagesLus::DUneAutreConvention(_) => format!("D'une autre convention :\n{}", textes),
        }
    };
    let mut rangees: Vec<RangeeRendue> = titre.into_iter().map(|t| RangeeRendue::de(SorteDeRangee::Partie, vec![Some(t)])).collect();
    for r in documents::bulletin::en_clair(ctx, p, impot)? {
        rangees.push(match r {
            RangeeDuBulletin::Detail(RangeeDuDetail::Partie(t)) | RangeeDuBulletin::Detail(RangeeDuDetail::Groupe(t)) => RangeeRendue::de(SorteDeRangee::Partie, vec![Some(t)]),
            RangeeDuBulletin::Detail(RangeeDuDetail::Cotisation(l)) => {
                let rangee = cotisation(&l);
                // Le texte qui fonde le taux : celui de sa rubrique dans la pile de la paie. Les lignes que le calcul
                // compose hors du bareme (les allegements) n'y sont pas ; toute autre y est, sinon la paie ne s'est pas
                // faite sur cette pile.
                match pile.rubrique(&l.id) {
                    Some(r) => {
                        let rangee = match &r.source {
                            Some(f) => rangee.avec_le_i(0, ce_qui_fonde(f)),
                            // Une somme : chaque ligne qui suit dit son texte.
                            None if r.composants_encaisses.is_some() => rangee.avec_le_i(0, "La somme des lignes qui suivent.".to_string()),
                            // Une garantie sans texte est celle du contrat que la compagnie a souscrit (`bareme_sante`,
                            // `bareme_prevoyance`).
                            None if du_contrat.contains(&r.id) => rangee.avec_le_i(0, concat!("Le taux du contrat de la compagnie, dit dans ", droit::page!(Employeur), ".").to_string()),
                            None => rangee,
                        };
                        // Ce qu'est sa base, quand la ligne la montre.
                        match engagement::base_dite::ce_qu_est_la_base(&pile, p, r)?.filter(|_| !l.masquer_base_et_taux) {
                            Some(dit) => rangee.avec_le_i(1, dit),
                            None => rangee,
                        }
                    }
                    None if engagement::calcul::ALLEGEMENTS.contains(&l.id) => match engagement::base_dite::ce_qui_fonde_l_allegement(&pile, p, &l.id)? {
                        Some(f) => rangee.avec_le_i(0, ce_qui_fonde(&f)),
                        None => rangee,
                    },
                    None => return Err(socle::refus!("La ligne « {} » de la paie n'est pas dans le barème sur lequel elle s'est calculée.", l.libelle)),
                }
            }
            RangeeDuBulletin::Detail(RangeeDuDetail::Dont(c)) => {
                let rangee = RangeeRendue::de(SorteDeRangee::Detail, vec![Some(c.dite()), None, None, None, Some(taux(c.taux)), euros(c.montant)]);
                match &c.source {
                    Some(f) => rangee.avec_le_i(0, ce_qui_fonde(f)),
                    None => rangee,
                }
            }
            // La ligne d'un rappel est la difference de deux calculs (`engagement::rappel::lignes_en_difference`), pas le taux
            // d'une rubrique : sans « i ».
            RangeeDuBulletin::Rappel(l) => cotisation(&l),
            RangeeDuBulletin::Detail(RangeeDuDetail::Total { libelle, salarie, employeur }) => {
                RangeeRendue::de(SorteDeRangee::SousTotal, vec![Some(libelle), None, None, euros(salarie), None, Some(socle::texte::euros(employeur))])
            }
            RangeeDuBulletin::Versement { designation, montant } => RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(designation), None, None, Some(socle::texte::euros(montant))]),
            RangeeDuBulletin::Montant { libelle, montant, sorte, compose } => {
                let dit = Some(socle::texte::euros(montant));
                let rangee = match sorte {
                    SorteDeMontantDuBulletin::MisEnValeur => RangeeRendue::de(SorteDeRangee::TotalGeneral, vec![Some(libelle), None, None, dit]),
                    SorteDeMontantDuBulletin::Dit => RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(libelle), None, None, dit]),
                    // Ce que l'employeur verse en tout, dans sa colonne.
                    SorteDeMontantDuBulletin::VerseParLEmployeur => RangeeRendue::de(SorteDeRangee::TotalGeneral, vec![Some(libelle), None, None, None, None, dit]),
                };
                match compose {
                    Some(de) => rangee.avec_le_i(0, de.to_string()),
                    None => rangee,
                }
            }
            RangeeDuBulletin::Impot(i) => {
                let rangee = RangeeRendue::de(
                    SorteDeRangee::Ligne,
                    vec![Some(i.libelle.to_string()), i.base.map(socle::texte::euros), i.taux.map(|t| taux(t.taux())), Some(socle::texte::euros(i.montant))],
                );
                // BOI-IR-PAS-30-10-20, § 10 (`atelier/reference/sources/bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`).
                rangee.avec_le_i(
                    0,
                    match i.taux {
                        Some(_) => "Le taux que l'administration fiscale transmet pour ce salarié ou, à défaut, celui de la grille par défaut (BOFiP, BOI-IR-PAS-30-10-20, § 10).",
                        None => "La retenue d'un salarié domicilié hors de France, à la place du prélèvement à la source (CGI, articles 182 A et 182 A bis).",
                    }
                    .to_string(),
                )
            }
        });
    }
    Ok(socle::ecran::TableauRendu::de(colonnes, rangees))
}

// ------------------------------------------------------------------ les outils

/// Les noms d'un dossier ; un dossier absent n'en a aucun, un dossier qui ne se lit pas se refuse.
fn noms_du_dossier(dossier: &Path) -> R<Vec<String>> {
    match std::fs::read_dir(dossier) {
        Ok(l) => l.map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()).map_err(|x| socle::echec::du_disque(dossier, &x))).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(socle::echec::du_disque(dossier, &e)),
    }
}



// ------------------------------------------------------------------ signature-apercu


// ------------------------------------------------------------------ envoi-apercu

/// Le dossier des retours ou vont les attestations qu'aucune fiche ne porte.
const A_RANGER: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("aer-a-ranger");

/// Le nom d'une piece dans l'archive d'un retour, sans ses dossiers.
fn nom_dans_l_archive(chemin: &str) -> &str {
    match chemin.rsplit_once('/') {
        Some((_, nom)) => nom,
        None => chemin,
    }
}

/// Une attestation d'un retour de nature 46, rattachee ou non a une fiche.
struct Attestation {
    nom_archive: String,
    qui: String,
    donnees: Vec<u8>,
    cle: Option<droit::contexte::IdSalarie>,
}

/// Une attestation d'un retour, par sa periode (`None` : le retour ne la dit pas) et le nom qu'elle porte.
type CleAttestation = (Option<Mois>, String);

/// Les attestations archivees (`attestations_archivees`), et les archives de nature 46 que leur lecteur ne lit pas.
struct AttestationsArchivees {
    vues: HashMap<CleAttestation, Vec<Attestation>>,
    illisibles: Vec<envois::retours::PieceIllisible>,
}

/// (periode, qui) -> les attestations du DERNIER retour qui le porte, lues
/// dans les retours 46, dans l'ordre de l'archive. `mois` : seulement cette periode. Une archive que
/// `retours::aer_spectacle` ne lit pas reste a sa place et se rend, les autres se lisent ; le disque remonte.
fn attestations_archivees(ctx: &Contexte, mois: Option<Mois>, seulement: Option<&[std::path::PathBuf]>) -> R<AttestationsArchivees> {
    let dossier = ctx.racine.join(envois::retours::RETOURS);
    // `fichiers` : seulement ces archives (la releve range ce qu'elle vient de telecharger).
    let mut fichiers: Vec<String> = match seulement {
        Some(liste) => liste.iter().map(|f| NomDeFichier::du(f).map(String::from)).collect::<R<_>>()?,
        None => noms_du_dossier(&dossier)?.into_iter().filter(|n| n.contains("_nature46_")).collect(),
    };
    fichiers.sort();
    let index: Vec<(droit::contexte::IdSalarie, String)> =
        ctx.salaries.iter().map(|(cle, v)| (cle.clone(),[v.nom.portee(), v.prenom.portee()].into_iter().flatten().collect::<Vec<_>>().join(" "))).collect();
    let mut vues: HashMap<CleAttestation, Vec<Attestation>> = HashMap::new();
    let mut illisibles = Vec::new();
    for nom in fichiers {
        let chemin = dossier.join(&nom);
        let octets = crate::depots::lire_octets(&chemin)?;
        let liste = match envois::retours::aer_spectacle(&octets) {
            Ok(l) => l,
            Err(e) => {
                illisibles.push(envois::retours::PieceIllisible::de(envois::retours::NatureDuRetour::AerSpectacle, &chemin, e)?);
                continue;
            }
        };
        let cles = envois::retours::rattacher(&liste.iter().map(|a| a.qui.as_str()).collect::<Vec<_>>(), &index);
        let mut de_ce_retour: HashMap<CleAttestation, Vec<Attestation>> = HashMap::new();
        for (a, cle) in liste.into_iter().zip(cles) {
            if let Some(m) = mois {
                if a.periode != Some(m) {
                    continue;
                }
            }
            de_ce_retour.entry((a.periode, a.qui.clone())).or_default().push(Attestation { nom_archive: a.nom_archive, qui: a.qui, donnees: a.donnees, cle });
        }
        vues.extend(de_ce_retour);
    }
    Ok(AttestationsArchivees { vues, illisibles })
}

/// `aer_manquantes` : les salaries dont France Travail a renvoye l'AER du mois, mais dont le PDF signe
/// n'est pas dans `sorties/<mois>/envoi/`. Une archive qui ne se lit pas ne nomme personne : le releve la note. `seul` :
/// le salarie d'une carte, et son attestation seule.
fn aer_manquantes(ctx: &Contexte, mois: Mois, seul: Option<&IdSalarie>) -> R<Vec<String>> {
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?;
    let (etiquette, aer) = (mois.etiquette(), documents::PieceDuMois::Aer);
    let mut out: Vec<String> = Vec::new();
    for groupe in attestations_archivees(ctx, Some(mois), None)?.vues.values() {
        let Some(att) = groupe.first().filter(|a| seul.is_none_or(|s| a.cle.as_ref() == Some(s))) else { continue };
        let rangee = match &att.cle {
            Some(cle) => sorties.existe(aer.dossier(), &envoi::nom_de_la_piece(aer, cle, &etiquette)?)?,
            None => false,
        };
        if !rangee {
            // Rattachee, la cle de sa fiche ; sinon, le nom que l'attestation porte.
            let nom = match &att.cle {
                Some(cle) => cle.to_string(),
                None => att.qui.clone(),
            };
            if !out.contains(&nom) {
                out.push(nom);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Les paies de `periode`, sous les numeros de contrat que la DSN a DECLARES (regle 4 : un numero se lit --
/// `ecrire_documents::paies_aux_numeros_declares`) ; ce qui les empeche de se lire se refuse.
fn paies_de_la_periode(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, periode: Mois, departs: &engagement::departs::Departs) -> R<Vec<engagement::calcul::Paie>> {
    let (_, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, periode, None, departs)?;
    Ok(paies)
}

/// Toutes les periodes que l'AER de `cle` pour `periode` doit porter (`documents::aer::periodes_attendues`). `None` : la
/// saisie de la periode n'est pas dans le logiciel (un mois d'avant lui) -- rien a quoi comparer. Les paies d'un mois qui
/// ne se lisent pas refusent la comparaison. `departs` : ce qui est parti, lu une fois par le geste.
fn periodes_attendues(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, par_mois: &mut HashMap<Mois, Vec<engagement::calcul::Paie>>, periode: Mois, cle: &droit::contexte::IdSalarie, departs: &engagement::departs::Departs,
) -> R<Option<Vec<engagement::calcul::Paie>>> {
    if !engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_une_saisie(periode)? {
        return Ok(None);
    }
    // `documents::aer` demande les paies d'un mois sans refus possible : le premier refus est garde, et rendu apres.
    let mut faute: Option<Echec> = None;
    let attendues = {
        let mut du_mois = |m: Mois| -> Vec<engagement::calcul::Paie> {
            if let Some(p) = par_mois.get(&m) {
                return p.clone();
            }
            match paies_de_la_periode(ctx, compagnie, m, departs) {
                Ok(p) => {
                    par_mois.insert(m, p.clone());
                    p
                }
                Err(e) => {
                    faute.get_or_insert(e);
                    Vec::new()
                }
            }
        };
        documents::aer::periodes_attendues(periode, cle, &mut du_mois)
    };
    if let Some(e) = faute {
        return Err(e);
    }
    attendues.map(Some)
}

/// `RangementAer` : ce que le rangement des AER a fait -- les PDF ecrits `(periode, cle, chemin)`, les attestations sans salarie
/// deposees a part `(qui, chemin)`, les refusees `(cle, periode, ecarts)`, les archives qui ne se lisent pas.
#[derive(Default)]
pub struct RangementAer {
    pub ecrits: Vec<(Mois, droit::contexte::IdSalarie, std::path::PathBuf)>,
    pub a_ranger: Vec<(String, std::path::PathBuf)>,
    pub refusees: Vec<(droit::contexte::IdSalarie, Mois, Vec<String>)>,
    pub illisibles: Vec<envois::retours::PieceIllisible>,
}

/// `ranger_aer(ctx, mois=mois)` : signe et range les AER deja archivees la ou l'envoi ira les chercher -- en phrases, pour la
/// releve (qui ne signe jamais malgre un ecart) ; et les archives qui ne se lisent pas, que la releve note.
pub(crate) fn ranger_aer(ctx: &Contexte, mois: Option<Mois>, fichiers: Option<&[std::path::PathBuf]>) -> R<(Vec<String>, Vec<envois::retours::PieceIllisible>)> {
    let fait = ranger_aer_detail(ctx, mois, fichiers, false)?;
    let mut phrases: Vec<String> = Vec::new();
    // `RangementAer.a_faire()` : d'abord les attestations sans salarie, puis les refusees (la paie ne les confirme pas).
    for (qui, _) in &fait.a_ranger {
        phrases.push(format!("Attestation France Travail de {} : aucun salarié ne porte ce nom. Déposée dans les retours, dossier « {} » ; vérifier la fiche.", qui, A_RANGER));
    }
    for (cle, periode, ecarts) in &fait.refusees {
        phrases.push(format!("Attestation France Travail de {} ({}) NON SIGNEE : elle ne dit pas ce que la paie dit ({}). La correction se fait sur la DSN, pas sur le PDF.", cle, periode, ecarts.join("; ")));
    }
    Ok((phrases, fait.illisibles))
}

/// Le rangement des AER revenues et ce qu'il a laisse. `forcer` : signer malgre un ecart (`aer --forcer`).
pub fn ranger_aer_detail(ctx: &Contexte, mois: Option<Mois>, fichiers: Option<&[std::path::PathBuf]>, forcer: bool) -> R<RangementAer> {
    use documents::aer::{authentifier, Authentification, Echec as AerEchec};
    let AttestationsArchivees { vues, illisibles } = attestations_archivees(ctx, mois, fichiers)?;
    let mut par_mois: HashMap<Mois, Vec<engagement::calcul::Paie>> = HashMap::new();
    // Ce qui est parti, lu une fois pour toutes les attestations.
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let compagnie = &variables_de_la_compagnie(&ctx.lu);
    let mut cles: Vec<&CleAttestation> = vues.keys().collect();
    cles.sort();
    // `RangementAer.a_faire()` : d'abord les attestations sans salarie, puis les refusees (la paie ne les confirme pas).
    let mut fait = RangementAer { illisibles, ..RangementAer::default() };
    for k in cles {
        let groupe = &vues[k];
        let (Some(periode), Some(cle)) = (k.0, groupe[0].cle.clone()) else {
            // On ne devine pas : un nom que le rapprochement ne reconnait pas est peut-etre un salarie archive.
            let refuge = ctx.racine.join(envois::retours::RETOURS).join(A_RANGER);
            std::fs::create_dir_all(&refuge).map_err(|e| socle::echec::du_disque(&refuge, &e))?;
            for att in groupe {
                let chemin = refuge.join(nom_dans_l_archive(&att.nom_archive));
                std::fs::write(&chemin, &att.donnees).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
                fait.a_ranger.push((att.qui.clone(), chemin));
            }
            continue;
        };
        // LA VERIFICATION SE FAIT SUR TOUTES LES ATTESTATIONS DU SALARIE A LA FOIS : au-dela de cinq periodes, France
        // Travail en edite plusieurs, et chacune ne porte qu'une partie des periodes attendues.
        let mut imprime: Vec<documents::aer::Ligne> = Vec::new();
        for att in groupe {
            let champs = documents::aer::champs(&att.donnees).map_err(|e| match e {
                AerEchec::Fabrique(e) | AerEchec::Autre(e) => e,
                AerEchec::Ecarts(e) => socle::echec::refus(e.join("; ")),
            })?;
            imprime.extend(documents::aer::lire_quantites(&champs)?);
        }
        if let Some(attendues) = periodes_attendues(ctx, compagnie, &mut par_mois, periode, &cle, &departs)? {
            let ecarts = documents::aer::ecarts(&imprime, &attendues)?;
            if !ecarts.is_empty() && !forcer {
                // Une seule fausse et rien ne part.
                fait.refusees.push((cle, periode, ecarts));
                continue;
            }
        }
        let signature = documents::bulletin::identite_de(&ctx.gabarits(), "signature")?.map(|f| f.to_string_lossy().into_owned());
        let cachet = documents::bulletin::identite_de(&ctx.gabarits(), "cachet")?;
        let ent = &ctx.entreprise;
        let mut signees: Vec<Vec<u8>> = Vec::new();
        for att in groupe {
            let a = Authentification {
                ent,
                aujourdhui: ctx.aujourdhui,
                signature: signature.as_deref(),
                // Deja verifiee ci-dessus, sur l'ensemble des attestations du salarie.
                paies: None,
                forcer,
                cachet_fichier: cachet.as_deref(),
            };
            match authentifier(&att.donnees, &a) {
                Ok(octets) => signees.push(octets),
                Err(AerEchec::Ecarts(e)) => return Err(socle::echec::refus(e.join("; "))),
                Err(AerEchec::Fabrique(e) | AerEchec::Autre(e)) => return Err(e),
            }
        }
        let donnees = if signees.len() == 1 { signees.remove(0) } else { documents::fabrique::fusion_octets(&signees, &disque::fichiers::dossier_temporaire())? };
        // Elle se range dans les sorties de son mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une
        // annee close : l'attestation de decembre qui arrive en fevrier entre dans l'archive de l'annee).
        let chemin = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, periode)?.ecrire(|sorties| {
            let cible = documents::PieceDuMois::Aer.dossier().sous(sorties);
            std::fs::create_dir_all(&cible).map_err(|e| erreur(Classe::Disque, e.to_string()))?;
            let chemin = cible.join(envoi::nom_fichier(documents::SorteDePieceProduite::Aer, &cle, &periode.etiquette()));
            std::fs::write(&chemin, donnees).map_err(|e| erreur(Classe::Disque, e.to_string()))?;
            Ok(chemin)
        })?;
        fait.ecrits.push((periode, cle, chemin));
    }
    Ok(fait)
}

/// Ce qui est du a chaque salarie du mois et ne se fabrique pas ici : l'AER Cinema Spectacle (`aer::due`), que France
/// Travail publie apres la DSN (retour 46), et l'attestation employeur de droit commun (`aer::attestation_fctu`), qu'elle
/// edite apres le signalement de fin de contrat. Par salarie : ce que son courriel dit absent. Calcule une fois par geste.
fn dues_a_part(paies: &[engagement::calcul::Paie]) -> R<HashMap<IdSalarie, Vec<&'static str>>> {
    let mut out: HashMap<IdSalarie, Vec<&'static str>> = HashMap::new();
    for p in paies {
        let siennes = out.entry(p.salarie.id.clone()).or_default();
        if documents::aer::due(p)? && !siennes.contains(&"aer") {
            siennes.push("aer");
        }
        if documents::aer::attestation_fctu(&p.engagement)? && !siennes.contains(&"attestation_fctu") {
            siennes.push("attestation_fctu");
        }
    }
    Ok(out)
}

/// CE QUE L'ECRAN DIT D'UNE AER DUE SUR CES PAIES DE `mois` ET PAS ENCORE REVENUE ; aucun : aucune n'est attendue. France
/// Travail la renvoie apres la DSN (Leandre, 24/12/2026 : « il faut d'abord envoyer la DSN pour que l'AER revienne », ou « la
/// DSN est partie, mais […] l'AER vient dans les quelques jours qui suivent » ; la fiche 1903 de net-entreprises, déposée, dit
/// « sous 48h »).
pub(crate) fn aer_a_venir(ctx: &Contexte, mois: Mois, paies: &[engagement::calcul::Paie]) -> R<Option<&'static str>> {
    let dsn = compagnie::etat_dsn::du_mois(ctx, mois, None)?;
    if !dsn.aer_attendue() || !dues_a_part(paies)?.values().any(|v| v.contains(&"aer")) {
        return Ok(None);
    }
    Ok(Some(match dsn.a_faire() {
        true => "envoyez d'abord la DSN",
        false => "DSN partie : elle arrive sous quelques jours",
    }))
}

/// CE QUI RESTE A ENVOYER AUX SALARIES DONT LES DOCUMENTS DE `mois` SONT PARTIS, dans l'ordre des papiers : ce que leur
/// dernier envoi a laisse de cote (`journal::Servi::laisses` ; il redit ce que les precedents laissaient encore), et l'AER
/// revenue depuis (`aer_arrivees`). Un salarie qui n'y est pas a tout recu.
pub(crate) fn papiers_restants(ctx: &Contexte, mois: Mois) -> R<HashMap<IdSalarie, Vec<PapierDuMois>>> {
    let mut restent: HashMap<IdSalarie, Vec<PapierDuMois>> = HashMap::new();
    for s in journal::lire(&ctx.racine, None, Some(mois), None)?.iter().filter_map(|l| l.documents()).flat_map(|e| &e.detail.salaries) {
        let mut laisses = Vec::new();
        for p in PapierDuMois::TOUTES {
            if s.laisses.contains(&p.fichier(&s.cle, mois)?) {
                laisses.push(*p);
            }
        }
        restent.insert(s.cle.clone(), laisses);
    }
    for cle in aer_arrivees(ctx, mois)? {
        let siens = restent.entry(cle).or_default();
        if !siens.contains(&PapierDuMois::Aer) {
            siens.push(PapierDuMois::Aer);
        }
    }
    restent.retain(|_, papiers| !papiers.is_empty());
    Ok(restent)
}

/// Ce que l'ecran dit de ce qui reste a envoyer a un salarie (`papiers_restants`).
pub(crate) fn reste_a_envoyer(papiers: &[PapierDuMois]) -> String {
    use socle::liste::ListeFermee as _;
    format!("Reste à envoyer : {}.", papiers.iter().filter_map(|p| p.libelle().ok()).collect::<Vec<_>>().join(", "))
}

/// LES SALARIES DONT L'AER DE `mois` EST REVENUE APRES L'ENVOI DE LEURS DOCUMENTS : elle est rangee avec les pieces du
/// mois, et aucun envoi note au journal ne la porte. Elle leur reste due. Un envoi qui ne nomme pas ses pieces ne dit pas
/// qu'elle manquait.
fn aer_arrivees(ctx: &Contexte, mois: Mois) -> R<std::collections::HashSet<IdSalarie>> {
    let (aer, etiquette) = (documents::PieceDuMois::Aer, mois.etiquette());
    let mut sans: HashMap<IdSalarie, bool> = HashMap::new();
    let lignes = journal::lire(&ctx.racine, None, Some(mois), None)?;
    for s in lignes.iter().filter_map(|l| l.documents()).flat_map(|e| &e.detail.salaries) {
        let elle = envoi::nom_de_la_piece(aer, &s.cle, &etiquette)?;
        let partie = s.pieces.is_empty() || s.pieces.contains(&elle);
        let encore = sans.entry(s.cle.clone()).or_insert(true);
        *encore = *encore && !partie;
    }
    sans.retain(|_, encore| *encore);
    if sans.is_empty() {
        return Ok(Default::default());
    }
    let rangees = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.noms(aer.dossier())?;
    let mut out = std::collections::HashSet::new();
    for cle in sans.into_keys() {
        if rangees.contains(&envoi::nom_de_la_piece(aer, &cle, &etiquette)?) {
            out.insert(cle);
        }
    }
    Ok(out)
}

/// Peut-on envoyer les documents du mois ? Ce qui l'empeche, ce qui est a savoir, et si une boite est posee.
struct Prets {
    empechements: Vec<String>,
    informations: Vec<String>,
    boite_liee: bool,
}

/// `documents_prets` : peut-on envoyer les documents du mois (ceux du salarie `seul`, d'une carte) ? Le moteur repond, et
/// dit pourquoi.
fn documents_prets(ctx: &Contexte, mois: Mois, paies: &[engagement::calcul::Paie], seul: Option<&IdSalarie>) -> R<Prets> {
    // LES DOCUMENTS PARTENT DES QU'UN ENGAGEMENT EST VALIDE : ils se fabriquent a leur envoi, depuis sa paie ecrite.
    let mut empechements: Vec<String> = Vec::new();
    if paies.is_empty() {
        // D'une carte, son engagement est valide mais sa paie peut etre mise de cote : la phrase de cote dit pourquoi.
        empechements.push(match seul {
            Some(cle) => format!("Aucune paie de {} ne peut partir ce mois-ci.", ctx.nomme(cle)),
            None => "Aucun engagement validé ce mois-ci : rien ne part d'un engagement en saisie.".to_string(),
        });
    }
    let mut informations: Vec<String> = Vec::new();
    let manquent = aer_manquantes(ctx, mois, seul)?;
    if !manquent.is_empty() {
        informations.push(format!(
            "L'attestation employeur (AER) est revenue de France Travail, mais elle n'est pas signée pour {} : la paie ne confirme pas ce qu'elle affiche, ou le nom n'est pas reconnu. Voir les messages de l'ouverture.",
            manquent.join(", ")
        ));
    }
    Ok(Prets { empechements, informations, boite_liee: crate::ouverture::boite_liee(ctx)? })
}

/// Un message prepare pour un salarie : ce que l'ecran montre avant l'envoi.
struct Message {
    cle: IdSalarie,
    nom: String,
    destinataire: Option<droit::fiche::Courriel>,
    papiers: Vec<PapierDuMois>,
}

/// Un message par salarie, et les pieces qui lui sont DUES, nommees sans etre fabriquees : le bulletin d'une paie qui a des
/// cachets, le certificat Conges Spectacles d'un contrat qui finit (`certificats_dus`), l'AER que France Travail a rendue
/// et qui est rangee. Le corps n'est pas compose : seuls ses refus (`Manque` d'une fiche Employeur sans nom
/// d'affichage ou sans signataire) sont gardes. 
fn preparer(ctx: &Contexte, paies: &[engagement::calcul::Paie], mois: Mois) -> R<Vec<Message>> {
    let ent = &ctx.entreprise;
    ent.nom_affichage.exigee(ent, droit::fiche::CaseEntreprise::NomAffichage)?;
    let sg = ent.signataire.exigee(ent, droit::fiche::CaseEntreprise::Signataire)?;
    if sg.prenom_affichage.remplie().is_none() {
        sg.prenom.exigee(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Prenom)?;
    }
    let (certificats, _) = crate::dossier_salarie::certificats_dus(ctx, paies)?;
    let mut messages: Vec<Message> = Vec::new();
    for s in paies.iter().map(|p| &p.salarie) {
        let cle = s.id.clone();
        if messages.iter().any(|m| m.cle == cle) {
            continue;
        }
        let de_lui = |p: &&engagement::calcul::Paie| p.salarie.id == cle;
        let mut papiers = Vec::new();
        if paies.iter().filter(de_lui).any(|p| !p.engagement.sans_paie()) {
            papiers.push(PapierDuMois::Bulletin);
        }
        if certificats.iter().any(|(c, _, pc)| *c == cle && pc.is_some()) {
            papiers.push(PapierDuMois::Certificat);
        }
        let aer = PapierDuMois::Aer;
        if documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.fichier(aer.piece().dossier(), &aer.fichier(&cle, mois)?)?.is_some() {
            papiers.push(aer);
        }
        messages.push(Message {
            nom: ctx.nomme(&cle),
            // Une fiche sans courriel se montre : ses documents s'impriment ; c'est l'envoi par courriel qui la refuse.
            destinataire: s.email.dite().map(|e| droit::fiche::Courriel::lire(&e.to_lowercase())).transpose()?,
            cle,
            papiers,
        });
    }
    Ok(messages)
}

/// Ce qui peut partir de `mois` (`engagement::etats::validees_du_mois` : la saisie des engagements valides et leurs paies
/// ecrites), numerote. L'envoi des documents (`envoyer_documents`) prepare ses messages sur les memes paies que l'apercu.
/// `departs` : ce qui est parti, lu une fois par le geste. Le chapitre refuse d'un salarie ne ferme pas les documents des
/// autres : il se rend a part, et sa phrase se dit (`phrases_de_cote`). `parmi` : les salaries choisis (celui d'une
/// carte, ceux qu'un envoi coche), dont seules les paies se lisent (« On ne charge que ce qu'on ouvre ») ; aucun : tout
/// le mois.
pub(crate) fn charger_le_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &engagement::departs::Departs, parmi: Option<&[IdSalarie]>) -> R<(Vec<engagement::calcul::Paie>, Vec<engagement::etats::PaieDeCote>)> {
    let de_lui = |s: Option<&IdSalarie>| parmi.is_none_or(|choisis| s.is_some_and(|x| choisis.contains(x)));
    // Un mois sans engagement valide n'a aucune paie.
    let (mut paies, de_cote) = match engagement::etats::validees_du_mois_et_de_cote(ctx, compagnie, mois, departs, &|v| de_lui(v.objet().carte().salarie.as_ref()))? {
        Some((_, paies, de_cote)) => (paies, de_cote),
        None => (Vec::new(), Vec::new()),
    };
    documents::ecrire_documents::numeroter(ctx, &mut paies, mois.annee(), departs)?;
    // Les versements de rappels des contrats finis ont leur bulletin du mois, apres les paies des engagements, a leur
    // numero d'entree (`gestes::depart::fabriquer_documents`).
    paies.extend(engagement::etats::versements_valides_du_mois_parmi(ctx, compagnie, mois, &|s| de_lui(Some(s)))?);
    Ok((paies, de_cote))
}

/// Ce que l'ecran dit des paies mises de cote : leurs documents ne partent pas, et la phrase dit pourquoi.
fn phrases_de_cote(de_cote: &[engagement::etats::PaieDeCote]) -> Vec<String> {
    de_cote.iter().map(|d| format!("{} Ses documents ne partent pas.", d.phrase())).collect()
}

/// LES SALARIES DONT LES DOCUMENTS DE `mois` NE PARTENT PAS ENCORE, un jour par salarie, le meme pour toutes ses lignes
/// (la boite des documents, leurs deux departs, l'etape Documents du mois, le carre Documents de la carte d'un
/// engagement ou d'un versement) : le dernier jour travaille de ses paies validees du mois, telles que leur validation
/// les a ecrites (`engagement::paie_ecrite::PaieEcrite::dernier_jour_travaille`), le plus tardif, quand il est apres
/// aujourd'hui. Avant ce jour, rien ne part, ni imprime ni par courriel, et rien ne se note. `parmi` : les seuls
/// salaries dont les paies se lisent (celui d'une carte ouverte seule, ceux qu'un depart coche) ; aucun : tout le mois.
///
/// Un engagement en saisie ne compte pas : ce qui n'est pas valide n'existe pas. Le versement de rappels d'un contrat
/// fini ne compte pas non plus : il paie un travail deja fait, et n'a pas de jour a attendre.
///
/// Un salarie dont une paie validee du mois ne dit pas son jour (sa carte ne se lit pas, sa page n'est pas ecrite ou ne
/// se lit pas, l'horaire que son calcul a lu ne se lit pas, ses periodes et leurs fiches ne vont pas ensemble) : ses
/// documents attendent, pour ce refus, que la chose se regle (`AttenteDesDocuments::Retenus`) ; ceux des autres partent.
/// Seule une panne du disque remonte.
pub(crate) fn pas_encore(ctx: &Contexte, mois: Mois, departs: &engagement::departs::Departs, parmi: Option<&[IdSalarie]>) -> R<HashMap<IdSalarie, AttenteDesDocuments>> {
    let de_lui = |s: Option<&IdSalarie>| s.filter(|x| parmi.is_none_or(|p| p.contains(x))).cloned();
    let mut attentes: HashMap<IdSalarie, AttenteDesDocuments> = HashMap::new();
    // Le plus tardif ; un refus l'emporte sur un jour, le premier refus reste.
    let mut attendre = |cle: IdSalarie, attente: AttenteDesDocuments| match (attentes.get(&cle), &attente) {
        (Some(AttenteDesDocuments::Retenus(_)), _) => {}
        (Some(AttenteDesDocuments::DesLe(avant)), AttenteDesDocuments::DesLe(jour)) if jour <= avant => {}
        _ => {
            attentes.insert(cle, attente);
        }
    };
    // Une carte validee qui ne se lit pas, ou a refaire, ne dit pas son jour.
    for c in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.attendues_du_mois(mois)? {
        if let Some(cle) = de_lui(c.objet.carte().salarie.as_ref()).filter(|_| c.objet.est_valide()) {
            attendre(cle, AttenteDesDocuments::Retenus(c.refus_pour(&ctx.lu, mois)));
        }
    }
    for e in engagement::etats::tels_qu_ecrits(ctx, mois, departs)? {
        let Some(v) = e.valide() else { continue };
        let Some(cle) = de_lui(e.objet().carte().salarie.as_ref()) else { continue };
        match v.page_ecrite(&ctx.racine, mois).and_then(|p| p.dernier_jour_travaille()) {
            Ok(None) => {}
            Ok(Some(jour)) => attendre(cle, AttenteDesDocuments::DesLe(jour)),
            Err(panne) if panne.vient_du_disque() => return Err(panne),
            Err(refus) => attendre(cle, AttenteDesDocuments::Retenus(refus)),
        }
    }
    attentes.retain(|_, attente| match attente {
        AttenteDesDocuments::DesLe(jour) => *jour > ctx.aujourdhui,
        AttenteDesDocuments::Retenus(_) => true,
    });
    Ok(attentes)
}

/// L'ATTENTE DES DOCUMENTS D'UN SALARIE POUR UN MOIS (`pas_encore`), la meme pour toutes ses lignes : ses documents
/// partent des un jour qui n'est pas venu, ou ils attendent, pour une raison. Un salarie qui n'en a pas voit ses documents
/// partir. Rien de lui ne part tant qu'elle dure, ni imprime ni par courriel, et rien ne se note.
#[derive(Debug, Clone)]
pub(crate) enum AttenteDesDocuments {
    /// Ses documents partent des ce jour, le dernier jour de son travail du mois (le plus tardif de ses paies validees,
    /// `engagement::paie_ecrite::PaieEcrite::dernier_jour_travaille`).
    DesLe(socle::date::Jour),
    /// Ils attendent, pour cette raison : une de ses paies validees du mois ne dit pas son jour.
    Retenus(Echec),
}

impl AttenteDesDocuments {
    /// Ce que toute ligne en dit en un mot : la pastille de la boite, le reste du carre, la case de l'etape. Le jour est
    /// le dernier jour travaille du mois que l'on regarde : son annee est celle du mois, et ne se redit pas.
    pub(crate) fn court(&self) -> String {
        match self {
            AttenteDesDocuments::DesLe(jour) => format!("dès le {}", jour.jj_mm()),
            AttenteDesDocuments::Retenus(_) => "en attente".to_string(),
        }
    }

    /// Ce que toute ligne en dit apres « ses documents », sans ponctuation finale (chaque ligne la sienne, comme ses
    /// voisines) : le jour, et le mois dont il est le dernier jour travaille ; ou la raison de l'attente, toujours dite :
    /// un refus dit quoi corriger, meme quand une paie mise de cote le redit a cote.
    pub(crate) fn ses_documents(&self) -> String {
        match self {
            AttenteDesDocuments::DesLe(jour) => format!("partent dès le {}, le dernier jour de son travail en {}", jour.jj_mm(), jour.mois_civil().nom(Graphie::Accentuee)),
            AttenteDesDocuments::Retenus(refus) => format!("attendent. {}", refus.phrase.trim_end_matches('.')),
        }
    }
}

/// L'ATTENTE DES DOCUMENTS DE CHAQUE SALARIE, `parmi` ceux que l'on regarde : son travail du mois (`pas_encore`), puis, pour
/// ceux dont le bulletin se fabrique (`a_fabriquer`), ce qu'une fiche ne dit pas encore (`depart::incomplets`).
fn attentes(
    ctx: &Contexte, mois: Mois, departs: &engagement::departs::Departs, parmi: Option<&[IdSalarie]>, a_fabriquer: &[IdSalarie], paies: &[engagement::calcul::Paie],
) -> R<HashMap<IdSalarie, AttenteDesDocuments>> {
    let mut attentes = pas_encore(ctx, mois, departs, parmi)?;
    for (cle, manque) in crate::gestes::depart::incomplets(ctx, mois, a_fabriquer, paies)? {
        attentes.entry(cle).or_insert(AttenteDesDocuments::Retenus(manque));
    }
    Ok(attentes)
}

/// LE REFUS D'UN DEPART OU PERSONNE NE PART (`empeches` : pourquoi, un par un ; `fin` : ce qui n'est pas fait) : il porte la
/// case que le premier des `cles` attend, s'il en attend une.
fn personne_ne_part(attentes: &HashMap<IdSalarie, AttenteDesDocuments>, cles: &[IdSalarie], empeches: &[String], fin: &str) -> Echec {
    let phrase = format!("{} {}", empeches.join(" "), fin);
    let attendue = cles.iter().find_map(|c| match attentes.get(c) {
        Some(AttenteDesDocuments::Retenus(e)) if e.classe == Some(Classe::CaseExigee) => Some(e.clone()),
        _ => None,
    });
    match attendue {
        Some(e) => e.reformuler(|_| phrase),
        None => refus(phrase),
    }
}

/// Les cles `cles` sans celles dont les documents ne partent pas encore (`pas_encore`), et ce que l'acte en dit, nomme
/// par `nom`.
fn sans_ceux_d_apres(cles: Vec<IdSalarie>, des_le: &HashMap<IdSalarie, AttenteDesDocuments>, nom: impl Fn(&IdSalarie) -> String) -> (Vec<IdSalarie>, Vec<String>) {
    let (mut autres, mut phrases) = (Vec::new(), Vec::new());
    for c in cles {
        match des_le.get(&c) {
            Some(attente) => phrases.push(format!("{} : ses documents {}.", nom(&c), attente.ses_documents())),
            None => autres.push(c),
        }
    }
    (autres, phrases)
}

/// `apercu_envoi` : ce que chaque salarie recevrait, sans rien envoyer ; depuis une carte (`salarie`), ce que lui seul
/// recevrait : seules ses paies se lisent, et ce qui empeche les autres ne l'empeche pas.
fn envoi_apercu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeEnvoiApercu) -> R<ApercuEnvoi> {
    let (le_mois, seul) = (c.mois, c.salarie.as_ref());
    let mois = le_mois;
    // Ce qui peut partir du mois, numerote ; ce qui est parti, lu une fois.
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let (paies, de_cote) = charger_le_mois(ctx, compagnie, mois, &departs, seul.map(std::slice::from_ref))?;
    let m = Moteur::nouveau(ctx, compagnie);
    let prets = documents_prets(ctx, mois, &paies, seul)?;
    let pret = prets.empechements.is_empty();
    // A QUI ILS PARTENT : le meme choix que l'envoi (`choisir`).
    let choix = choisir(ctx, compagnie, mois, &paies)?;
    // Ceux dont le travail du mois n'est pas fini, ou dont le bulletin a fabriquer attend une case : rien ne part encore pour
    // eux. Des documents partis et a jour restent ce qu'ils sont.
    let mut a_fabriquer: Vec<IdSalarie> = paies.iter().map(|p| p.salarie.id.clone()).filter(|c| !choix.a_jour.contains(c)).collect();
    a_fabriquer.sort();
    a_fabriquer.dedup();
    let des_le = attentes(ctx, mois, &departs, seul.map(std::slice::from_ref), &a_fabriquer, &paies)?;
    // CE QUI PARTIRA, nomme sans etre fabrique : les documents s'ecrivent, numerotes, a l'envoi (`envoyer_documents`).
    let messages = if pret { preparer(ctx, &paies, mois)? } else { Vec::new() };
    let (mut expediteur, mut avertissements) = (String::new(), phrases_de_cote(&de_cote));
    if prets.boite_liee {
        // La boite qui enverrait, quand des documents sont dus.
        if !messages.is_empty() {
            expediteur = compte_de_la_boite(ctx)?.to_lowercase();
            let sg = ctx.entreprise.signataire.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Signataire)?;
            if let Some(signataire) = sg.email.portee().map(str::to_lowercase).filter(|s| *s != expediteur) {
                avertissements.push(format!(
                    "Les messages partiront de {} (la boîte posée), pas de {} (le courriel du signataire, fiche Employeur).",
                    expediteur, signataire
                ));
            }
        }
        let sans: Vec<String> = messages.iter().filter(|x| x.destinataire.is_none()).map(|x| nom_de_la_paie(&paies, &x.cle)).collect();
        if !sans.is_empty() {
            avertissements.push(sans_courriel_dit(&sans.join(", ")));
        }
    }
    // Ce qui est deja parti : la meme lecture que la case Documents de l'engagement (`etapes::documents_partis`).
    let partis = crate::etapes::documents_partis(ctx, mois, &m.etats_du_mois(le_mois)?)?;
    let du_mois = envois::journal::lire(&ctx.racine, Some(documents::Acte::Documents), Some(mois), None)?;
    // L'AER NE SE FABRIQUE PAS : France Travail la renvoie apres la DSN ; due et pas encore la, sa ligne le dit.
    let a_venir = aer_a_venir(ctx, mois, &paies)?;
    let attendues = match a_venir {
        Some(_) => dues_a_part(&paies)?,
        None => HashMap::new(),
    };
    let messages: Vec<MessageVu> = messages
        .into_iter()
        .map(|x| {
            let renvoi = choix.renvois.get(&x.cle);
            let empeche = choix.empeches.get(&x.cle).cloned();
            let parti = partis.get(&x.cle);
            let attente = des_le.get(&x.cle).cloned();
            let restent: Vec<PapierDuMois> = choix.restes.get(&x.cle).into_iter().flatten().copied().collect();
            let pastille = match (&attente, renvoi, &empeche) {
                // Son travail du mois n'est pas fini, ou une de ses paies ne dit pas son jour : rien ne part encore.
                (Some(attente), _, _) => Some(Pastille::de(socle::ecran::EtatDEcran::EnAttente, &attente.court())),
                // Un renvoi : des documents corriges, qui remplacent ceux deja partis (a faire partir).
                (None, Some(r), _) => Some(Pastille::de(socle::ecran::EtatDEcran::AFaire, &format!("documents corrigés — remplacent ceux du {}", r.envoye_le.jj_mm_aaaa()))),
                // Ce qui a change ne se lit pas : rien ne repart, la phrase de son rang dit pourquoi.
                (None, None, Some(_)) => Some(Pastille::de(socle::ecran::EtatDEcran::Refuse, "ne repartent pas")),
                (None, None, None) => None,
            };
            let charge = || crate::etapes::ChargeDuSalarieDuMois { mois, salarie: x.cle.clone() };
            // Ce qui est deja parti pour lui ce mois-ci, envoi par envoi.
            let pastille_ouvre = (renvoi.is_some() || parti.is_some()).then(|| crate::etapes::action(Route::DocumentsPartis, charge(), None, "Ce qui est parti…".into()));
            let mut papiers: Vec<PapierDuSalarie> = Vec::new();
            for papier in PapierDuMois::TOUTES.iter().copied() {
                let fichier = papier.fichier(&x.cle, mois)?;
                // Parti et a jour, il dit son jour et s'ouvre tel qu'il est parti ; corrige ou laisse, il est a envoyer.
                let envoye = parti.filter(|_| renvoi.is_none() && !restent.contains(&papier)).and_then(|p| parti_le(&du_mois, &x.cle, &fichier, x.papiers.contains(&papier).then_some(p.quand)));
                let la = x.papiers.contains(&papier);
                let attendue = papier == PapierDuMois::Aer && !la && attendues.get(&x.cle).is_some_and(|d| d.contains(&"aer"));
                if envoye.is_none() && !la && !attendue {
                    continue;
                }
                let ouvre = match (envoye, papier) {
                    (Some(_), _) => Some(crate::etapes::action(Route::PiecePartie, ChargePiecePartie { mois, fichier }, None, "Ouvrir".into())),
                    (None, PapierDuMois::Aer) if la => Some(crate::etapes::action(Route::PiecePartie, ChargePiecePartie { mois, fichier }, None, "Ouvrir".into())),
                    // Un papier a fabriquer qui attend une case ne se montre pas encore ; l'AER pas encore la non plus.
                    (None, PapierDuMois::Bulletin) if !matches!(attente, Some(AttenteDesDocuments::Retenus(_))) => Some(crate::etapes::action(Route::ApercuDuBulletin, charge(), None, "Ouvrir".into())),
                    (None, PapierDuMois::Certificat) if !matches!(attente, Some(AttenteDesDocuments::Retenus(_))) => Some(crate::etapes::action(Route::ApercuDuCertificat, charge(), None, "Ouvrir".into())),
                    (None, _) => None,
                };
                let pastille = match (envoye, attendue) {
                    (Some(quand), _) => Some(Pastille::de(socle::ecran::EtatDEcran::Fait, &format!("envoyé{} le {}", if papier == PapierDuMois::Aer { "e" } else { "" }, quand.jour().jj_mm()))),
                    (None, true) => a_venir.map(|dit| Pastille::de(socle::ecran::EtatDEcran::Information, dit)),
                    (None, false) => None,
                };
                papiers.push(PapierDuSalarie { papier, ouvre, pastille });
            }
            Ok(MessageVu {
                papiers,
                tout: !choix.a_jour.contains(&x.cle) && restent.is_empty(),
                restent,
                renvoi: renvoi.is_some(),
                pastille,
                pastille_ouvre,
                changements: renvoi.into_iter().flat_map(changements_dits).collect(),
                empeche,
                attente,
                choisissables: x.papiers,
                cle: x.cle,
                nom: x.nom,
            })
        })
        .collect::<R<_>>()?;
    let demande = crate::coffre::rendue(&ctx.racine, demande_documents(ctx, mois)?)?;
    // Les departs ouverts : rien ne part tant qu'un empechement reste ou qu'aucun salarie du mois n'a fini son travail.
    let cases = vec![crate::declaration::cle!(ChargeDocumentsImprimer, papiers)];
    let coches = PartDesDocuments { papiers: messages.iter().flat_map(MessageVu::coches).collect() };
    // Ceux dont le travail du mois n'est pas fini ne s'offrent pas : rien ne part encore pour eux.
    let partants = messages.iter().filter(|x| x.attente.is_none()).count();
    // Sa charge porte deja les papiers coches a l'ouverture : jouee telle quelle, elle fait partir exactement cela.
    let charge = ChargeDocumentsImprimer { mois, salaries: None, papiers: Some(coches.papiers.clone()) };
    let depart = |route, libelle| GesteDesDocuments::avec_cases(route, charge.clone(), libelle, cases.clone(), coches.clone(), crate::SansCharge {});
    let gestes = match (pret && partants > 0, prets.boite_liee) {
        (false, _) => Vec::new(),
        (true, false) => vec![depart(Route::DocumentsImprimer, IMPRIMER).principal()],
        (true, true) => vec![
            depart(Route::DocumentsImprimer, IMPRIMER),
            depart(Route::EnvoyerDocuments, if coches.papiers.is_empty() { REENVOYER_PAR_COURRIEL } else { ENVOYER_PAR_COURRIEL }).principal().exigeant(demande).montrant_les_courriels(crate::imprevus::CircuitDesCourriels::Documents),
        ],
    };
    // CE QUE LA BOITE DIT EN TETE : ce qui empeche les documents de partir ; ce qui est mis
    // de cote, l'adresse qui part, qui n'a pas de courriel ; une compagnie fictive, ou rien ne part.
    use socle::ecran::EtatDEcran;
    let information = |x: String| crate::Encart::de(EtatDEcran::Information, "", x);
    let mut encarts: Vec<crate::Encart> = Vec::new();
    encarts.extend(prets.empechements.into_iter().map(|x| crate::Encart::de(EtatDEcran::AFaire, "", x)));
    encarts.extend(avertissements.into_iter().chain(prets.informations).map(information));
    if prets.boite_liee && !gestes.is_empty() && compagnie::demo::branchement(&ctx.racine)?.joue() {
        encarts.push(crate::Encart::de(EtatDEcran::Information, "", "Rien ne part : les courriels se montrent aussitôt."));
    }
    let phrase = socle::phrase!("Documents à envoyer par courriel, de {} : {}.", expediteur, socle::ecran::compte(messages.len(), "message", "messages"));
    let rangs = messages.into_iter().map(|x| x.en_rang()).collect::<R<_>>()?;
    let titre = match seul {
        Some(cle) => format!("Les documents de {} — {}", ctx.nomme(cle), mois.libelle(Graphie::Accentuee)),
        None => format!("Les documents — {}", mois.libelle(Graphie::Accentuee)),
    };
    Ok(ApercuEnvoi { phrase, boite: crate::ecran::EcranEnBoite { titre, fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran: EcranDesDocuments { encarts, gestes, rangs, ..EcranDesDocuments::vide() } } })
}

/// Le dernier envoi du mois (`lignes`) qui a porte le papier `fichier` a `cle` ; `sinon`, pour un envoi qui ne nomme pas ses
/// pieces : il les portait toutes.
fn parti_le(lignes: &[journal::Ligne], cle: &IdSalarie, fichier: &NomDeFichier, sinon: Option<socle::paris::InstantOuJour>) -> Option<socle::paris::InstantOuJour> {
    let siens: Vec<(&journal::Ligne, &journal::Servi)> = lignes.iter().flat_map(|l| l.documents().into_iter().flat_map(move |e| e.detail.salaries.iter().map(move |s| (l, s)))).filter(|(_, s)| s.cle == *cle).collect();
    let nomme = siens.iter().filter(|(_, s)| s.pieces.contains(fichier)).map(|(l, _)| l.quand()).max();
    nomme.or_else(|| sinon.filter(|_| siens.iter().any(|(_, s)| s.pieces.is_empty())))
}

/// LA DEMANDE DU MOT DE PASSE avant d'envoyer les documents de `mois` : l'apercu la rend a la page, l'envoi la pose
/// lui-meme quand rien n'a ete tape.
fn demande_documents(ctx: &Contexte, mois: Mois) -> R<compagnie::demande::DemandeDuMotDePasse> {
    crate::coffre::demande(&ctx.racine, &format!("envoyer par courriel aux salariés cochés leurs documents {}", socle::texte::de(&mois.libelle(Graphie::Accentuee))))
}

/// Ce que l'ecran dit d'un renvoi : chaque ligne de ce qui a change, ou qu'aucun montant n'a bouge.
fn changements_dits(r: &envoi::Renvoi) -> Vec<String> {
    if r.changements.is_empty() {
        vec![envois::envoi::MONTANTS_INCHANGES.trim_start_matches([' ', '-']).to_string()]
    } else {
        r.changements.iter().map(|l| l.trim_start().trim_start_matches("- ").to_string()).collect()
    }
}

/// L'adresse de la boite qui enverrait. Celle de la compagnie fictive est le courriel du signataire (sa fiche
/// Employeur le demande) ; sinon l'adresse posee avec le mot de passe (jamais le mot de passe), ou celle de
/// `COURRIEL_COMPTE` quand elle est posee.
fn compte_de_la_boite(ctx: &Contexte) -> R<String> {
    if compagnie::demo::branchement(&ctx.racine)?.joue() {
        let mail = ctx.entreprise.signataire.dite().and_then(|s| s.email.remplie()).map(String::from);
        return mail.ok_or_else(|| {
            droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::Signataire)
                .a_la_case(droit::fiche::CaseSignataire::Email)
                .refus(Classe::Manque, "Le courriel du signataire manque : la compagnie fictive envoie de lui.")
        });
    }
    compagnie::boite::adresse(&ctx.racine)?.ok_or_else(|| erreur(Classe::Manque, concat!("L'adresse de la boîte courriel n'est pas posée : la poser avec son mot de passe, dans ", droit::page!(MotsDePasse), ".")))
}

// ------------------------------------------------------------------ ce que toutes les routes partagent

/// `Refuse` : un refus ordinaire, avec sa phrase.
pub(crate) fn refus(message: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, message)
}

/// La boite qui envoie, selon le branchement de la compagnie (`demo::branchement`) : le simulateur ecrit les messages
/// sans les envoyer ; le message refuse, avant la preuve et avant toute ligne au journal des depots ; le monde prend la
/// vraie boite, et sans adresse, mot de passe et serveurs, il n'y en a pas (`BoiteAbsente`).
pub(crate) fn client_courriel(ctx: &Contexte) -> R<Box<dyn Courriel>> {
    let branchement = compagnie::demo::branchement(&ctx.racine)?;
    branchement.ouvrir()?;
    if branchement.joue() {
        return Ok(Box::new(BoiteSimulee::du_contexte(ctx)?));
    }
    if !compagnie::boite::disponible(&ctx.racine)? {
        return Err(socle::echec::cle(compagnie::boite::pourquoi_fermee(&ctx.racine, concat!("Aucune boîte courriel : poser son adresse, son mot de passe et ses serveurs dans ", droit::page!(MotsDePasse), "."))?, "courriel").reclasser(Classe::BoiteAbsente));
    }
    let client = compagnie::boite::client_du_contexte(ctx)?;
    Ok(Box::new(client))
}

/// Les identifiants de la saisie : `expediteur`, la boite qui envoie, en minuscules ; une adresse que le journal garde.
pub(super) fn expediteur_de(client: &dyn Courriel) -> R<droit::fiche::Courriel> {
    droit::fiche::Courriel::lire(&client.compte().to_lowercase())
}

// ------------------------------------------------------------------ envoyer-documents

charge! {
    motdepasse = crate::declaration::dit("Mot de passe du logiciel", "le mot de passe du logiciel ; sans lui, le moteur le demande à un humain");
    /// La charge de `envoyer-documents` : le mois, les papiers coches ou les salaries choisis (tous sinon), et le mot de passe
    /// du logiciel tape pour l'envoi.
    #[derive(Debug)]
    struct ChargeEnvoyerDocuments {
        mois: Mois = legendes::MOIS,
        salaries: Option<Vec<IdSalarie>> = SALARIES,
        papiers: Option<Vec<PapierVoulu>> = PAPIERS,
    }
}

/// Envoie a chaque salarie ses documents du mois, sur le mot de passe du logiciel tape pour l'envoi. Irreversible.
fn envoyer_documents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeEnvoyerDocuments, mot_de_passe: Option<&socle::secret::Secret>, ouvrir: Ouvrir) -> R<DocumentsEnvoyes> {
    let preuve = Preuve::du_mot_de_passe(mot_de_passe.cloned());
    let prepare = preparer_envoi(ctx, compagnie, c.mois, c.salaries, c.papiers.as_deref(), Some(&preuve), ouvrir)?;
    expedier_envoi(ctx, prepare, c.mois, &preuve, INTERFACE)
}

/// `envoyer_documents(ctx, mois, preuve=..., qui=...)` : la meme operation, `qui` et la preuve donnes (l'horloge de
/// la compagnie fictive passe `horloge` et une boite muette).
pub(crate) fn envoyer_documents_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, preuve: &Preuve, qui: &str, ouvrir: Ouvrir) -> R<DocumentsEnvoyes> {
    let prepare = preparer_envoi(ctx, compagnie, mois, None, None, Some(preuve), ouvrir)?;
    expedier_envoi(ctx, prepare, mois, preuve, qui)
}

const RIEN_DE_COCHE: &str = "Rien n'est coché : cochez au moins un papier. Rien n'est parti.";

/// La route `documents-imprimer` : les documents du mois des salaries choisis (`salaries`, tous sinon), fabriques comme
/// pour l'envoi par courriel (`depart::fabriquer_documents`), reunis en un seul PDF a imprimer, salarie par salarie, et
/// remis en main propre. L'IMPRESSION EST UN DEPART : ce qui est remis au salarie est parti. Les numeros des bulletins et
/// des certificats s'ecrivent dans les paies, le journal note `documents` (`remise`) avec la version de chaque
/// engagement, et la paie est figee comme par le courriel. Rien ne quitte le poste : aucun mot de passe.
pub(crate) fn documents_imprimer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeDocumentsImprimer, qui: &str) -> R<DocumentsImprimes> {
    let mois = c.mois;
    let salaries_choisis = salaries_choisis(c.salaries, c.papiers.as_deref())?;
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let (paies, de_cote) = charger_le_mois(ctx, compagnie, mois, &departs, None)?;
    if paies.is_empty() {
        return Err(erreur(
            Classe::AucunDocument,
            format!("{} : aucun engagement validé, aucun document à imprimer. Rien ne part d'un engagement en saisie.", mois.libelle(Graphie::Accentuee)),
        ));
    }
    let mut cles: Vec<IdSalarie> = Vec::new();
    let mut noms: HashMap<IdSalarie, String> = HashMap::new();
    for p in &paies {
        let cle = p.salarie.id.clone();
        if cles.contains(&cle) || salaries_choisis.as_ref().is_some_and(|l| !l.iter().any(|s| cle == *s)) {
            continue;
        }
        noms.insert(cle.clone(), nom_du_salarie(&p.salarie));
        cles.push(cle);
    }
    if cles.is_empty() {
        return Err(refus("Aucun salarié coché. Rien n'est imprimé."));
    }
    let choix = choisir(ctx, compagnie, mois, &paies)?;
    // Un salarie empeche (ce qui a change ne se lit pas), ou dont le travail du mois n'est pas fini (`pas_encore`), ne
    // s'imprime pas : l'acte le dit ; les autres s'impriment.
    let (cles, mut empeches) = choix.sans_les_empeches(cles, |c| nom_de_la_paie(&paies, c));
    let attendent = attentes(ctx, mois, &departs, Some(&cles), &cles, &paies)?;
    let demandes = cles.clone();
    let (cles, apres) = sans_ceux_d_apres(cles, &attendent, |c| nom_de_la_paie(&paies, c));
    empeches.extend(apres);
    if cles.is_empty() {
        return Err(personne_ne_part(&attendent, &demandes, &empeches, "Rien n'est imprimé."));
    }
    let part = ce_qui_part(ctx, mois, &paies, &choix, c.papiers.as_deref(), &cles)?;
    // Les paies que la fabrication ecrit, et leurs numeros, se tiennent dans le brouillon du geste, pose une fois ses
    // refus passes : un refus n'ecrit aucune paie.
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    let documents = crate::gestes::depart::fabriquer_documents(ctx, compagnie, mois, &cles, qui)?;
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?;
    let etiq = c.mois.etiquette();
    let mut pieces: Vec<std::path::PathBuf> = Vec::new();
    let mut salaries: Vec<journal::Servi> = Vec::new();
    for cle in &cles {
        let mut siennes: Vec<std::path::PathBuf> = Vec::new();
        for papier in PapierDuMois::TOUTES.iter().filter(|p| part.seuls.get(cle).is_none_or(|s| s.contains(p))) {
            if let Some(f) = sorties.fichier(papier.piece().dossier(), &papier.fichier(cle, mois)?)? {
                siennes.push(f);
            }
        }
        salaries.push(journal::Servi {
            cle: cle.clone(),
            nom: noms.get(cle).cloned(),
            pieces: siennes.iter().map(|p| NomDeFichier::du(p)).collect::<R<_>>()?,
            resume: std::marker::PhantomData,
            renvoi: choix.renvois.contains_key(cle),
            laisses: part.laisses(cle, mois)?,
        });
        pieces.extend(siennes);
    }
    if pieces.is_empty() {
        return Err(refus(format!("Aucun document écrit pour {} : rien à imprimer.", mois.libelle(Graphie::Accentuee))));
    }
    let versions = journal::versions_du_mois(ctx, mois, &envois::journal::lu(&ctx.racine)?.departs, |cle, _, _| cles.contains(cle))?;
    let impression = sorties.ecrire(|s| crate::gestes::signature::reunir_pour_imprimer(s, "documents", &etiq, &pieces))?;
    let qui_les_recoit: Vec<String> = cles.iter().filter_map(|cle| noms.get(cle).map(|nom| nom_a_l_ecran(ctx, cle, nom))).collect();
    let quoi = format!("{} à imprimer pour {}, à remettre en main propre", socle::texte::de(&mois.libelle(Graphie::Accentuee)), qui_les_recoit.join(", "));
    let phrase = socle::phrase!("Documents {}.", quoi);
    let mut avertissements = phrases_de_cote(&de_cote);
    avertissements.extend(empeches);
    avertissements.extend(documents.avertissements.iter().cloned());
    // Le PDF tel que sa boite le propose, avec ce qu'il faut savoir (un salarie qui ne part pas encore, un mis de cote),
    // dit la seulement.
    let fichier_ecrit = crate::gestes::signature::pdf_a_imprimer(ctx, &impression, "Fichier écrit", format!("documents {}.", quoi))?.sachant(avertissements);
    documents.engager(ctx, mois)?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    let detail = journal::DetailDocuments { salaries, remise: documents::ModeDeRemise::Imprime, expediteur: None, durees_ms: None, partis: None, echec_a: None };
    let reponse = format!("documents de {} salarié(s) imprimés pour une remise en main propre", cles.len());
    noter(ctx, journal::Ligne::Documents(par_courriel(Some(c.mois), qui, true, "", &reponse, detail, Some(versions))))?;
    Ok(DocumentsImprimes {
        fichier_ecrit,
        phrase,
        salaries: cles,
    })
}

/// Le nom du salarie `cle` tel que l'ecran le montre (`routes::nom_a_l_ecran`), lu de sa fiche ; quand la fiche n'est
/// plus la, celui que sa paie porte (`de_la_paie`).
fn nom_a_l_ecran(ctx: &Contexte, cle: &IdSalarie, de_la_paie: &str) -> String {
    match ctx.salaries.get(cle) {
        Some(s) => super::nom_a_l_ecran(s, cle),
        None => de_la_paie.to_string(),
    }
}

/// Le nom d'un salarie tel que sa paie le porte (`ChampsSalarie::nomme`) ; une fiche sans nom se designe par sa cle.
fn nom_du_salarie(s: &droit::fiche::SalarieDuContrat) -> String {
    super::nom_a_l_ecran(s, &s.id)
}

/// Les messages, le compte verifie -- rien n'est parti.
pub(crate) struct EnvoiPrepare {
    pub(crate) messages: Vec<envoi::Message<IdSalarie>>,
    pub(crate) expediteur: droit::fiche::Courriel,
    pub(crate) avertissements: Vec<String>,
    /// A qui les documents partent, et pourquoi (`choisir`) : le journal en garde l'empreinte et le resume.
    pub(crate) choix: Choix,
    /// Les documents fabriques pour ceux a qui ils partent ; leurs numeros s.ecrivent quand ils sont partis.
    documents: crate::gestes::depart::DocumentsFabriques,
    /// Les papiers coches de chacun, et ceux qui restent a envoyer.
    part: CeQuiPart,
    client: Box<dyn Courriel>,
    /// La preuve deja verifiee avant la fabrique (`preparer_envoi` avec une preuve) : l.expedition ne la redemande pas.
    preuve: Option<Preuve>,
    /// La duree de la preparation (lecture du mois, messages, boite) : le journal la garde.
    preparation: std::time::Duration,
}
/// A QUI LES DOCUMENTS DU MOIS PARTENT. Chaque salarie du mois est dans l'un de cinq cas, lus dans le journal
/// (`crate::etapes::documents_partis` : ce que l'engagement sait de ce qui est parti) et dans ses engagements :
///
/// * ses documents ne sont jamais partis : ils partent, avec le premier courriel ;
/// * ils sont partis, et la paie d'un de ses engagements a change depuis la version sur laquelle ils sont partis
///   (`engagement::etats::a_refaire`, un bulletin rectificatif) : ils repartent refaits, avec le courriel qui dit ce qui
///   a change (`envoi::CORPS_RENVOI`, `envoi::ce_qui_a_change` : ce que la paie compte, `bulletins_a_refaire`) ;
/// * ils sont partis et ce qui a change ne se lit pas (`CeQuiAChange::Empeche`) : rien ne repart pour lui, la phrase
///   de son refus le dit, et les autres partent ;
/// * ils sont partis, sa paie n'a pas bouge et il reste des papiers a lui envoyer (`papiers_restants` : ceux qu'on a laisses
///   de cote, l'AER revenue depuis) : ils partent, seuls ;
/// * ils sont partis et sa paie n'a pas bouge : ils ne repartent pas.
///
/// Quand TOUS sont a jour, l'envoi est un renvoi voulu, a l'identique : tous repartent, avec le premier courriel.
#[derive(Default)]
pub(crate) struct Choix {
    /// Ceux dont la paie a change depuis l'envoi de leurs documents : le jour de l'envoi, ce qui a change.
    pub(crate) renvois: HashMap<IdSalarie, envoi::Renvoi>,
    /// Ceux dont les documents sont partis et dont ce qui a change ne se lit pas : la phrase de son refus.
    pub(crate) empeches: HashMap<IdSalarie, String>,
    /// Ceux dont les documents sont partis, dont la paie n'a pas change, et a qui il reste des papiers a envoyer : lesquels.
    pub(crate) restes: HashMap<IdSalarie, Vec<PapierDuMois>>,
    /// Ceux dont les documents sont partis et dont la paie n'a pas change.
    pub(crate) a_jour: std::collections::HashSet<IdSalarie>,
}

impl Choix {
    /// Ce qui part, parmi les messages de tout le mois sans les empeches (`sans_les_empeches`) : ceux qui ne sont pas a
    /// jour ; s'ils le sont tous, tous.
    pub(crate) fn garder<T>(&self, messages: Vec<T>, cle: impl Fn(&T) -> &IdSalarie) -> Vec<T> {
        if messages.iter().all(|m| self.a_jour.contains(cle(m))) {
            return messages;
        }
        messages.into_iter().filter(|m| !self.a_jour.contains(cle(m))).collect()
    }

    /// Ce que l'acte dit d'un salarie empeche parmi `cles`, nomme par `nom` : ses documents ne partent pas, et
    /// pourquoi. Rend les autres cles, et ces phrases.
    pub(crate) fn sans_les_empeches(&self, cles: Vec<IdSalarie>, nom: impl Fn(&IdSalarie) -> String) -> (Vec<IdSalarie>, Vec<String>) {
        let (empeches, autres): (Vec<IdSalarie>, Vec<IdSalarie>) = cles.into_iter().partition(|c| self.empeches.contains_key(c));
        let phrases = empeches.iter().filter_map(|c| self.empeches.get(c).map(|p| empeche_dit(&nom(c), p))).collect();
        (autres, phrases)
    }
}

/// CE QUI PART A CHACUN, ET CE QUI EST LAISSE (`ce_qui_part`).
struct CeQuiPart {
    /// Ceux a qui ne partent que certains papiers, et lesquels ; les autres les recoivent tous.
    seuls: HashMap<IdSalarie, Vec<PapierDuMois>>,
    /// Ce qui reste du a chacun une fois ses papiers coches partis.
    laisses: HashMap<IdSalarie, Vec<PapierDuMois>>,
}

impl CeQuiPart {
    /// Les fichiers laisses de cote pour `cle`, tels que le journal les ecrit.
    fn laisses(&self, cle: &IdSalarie, mois: Mois) -> R<Vec<NomDeFichier>> {
        self.laisses.get(cle).into_iter().flatten().map(|p| p.fichier(cle, mois)).collect()
    }

    /// Les seules pieces de chacun (`envoi::preparer_avec`).
    fn pieces(&self) -> HashMap<IdSalarie, Vec<documents::PieceDuMois>> {
        self.seuls.iter().map(|(c, p)| (c.clone(), p.iter().map(|x| x.piece()).collect())).collect()
    }
}

/// Ce qui part aux salaries `cles`. Sans papier coche (`papiers`), ce qui leur est du (`Choix::restes`, tout sinon). Des
/// papiers coches : eux seuls, parmi ceux du mois ; ce qui restait du et n'est pas coche est laisse, et reste a envoyer (l'AER,
/// `aer_arrivees` le dit deja). Les documents corriges partent ensemble : leur courriel dit au salarie de ne garder qu'eux.
fn ce_qui_part(ctx: &Contexte, mois: Mois, paies: &[engagement::calcul::Paie], choix: &Choix, papiers: Option<&[PapierVoulu]>, cles: &[IdSalarie]) -> R<CeQuiPart> {
    let Some(voulus) = papiers else {
        return Ok(CeQuiPart { seuls: choix.restes.clone(), laisses: HashMap::new() });
    };
    let mut part = CeQuiPart { seuls: HashMap::new(), laisses: HashMap::new() };
    for m in preparer(ctx, paies, mois)?.into_iter().filter(|m| cles.contains(&m.cle)) {
        let (coches, autres): (Vec<PapierDuMois>, Vec<PapierDuMois>) = m.papiers.iter().partition(|p| voulus.iter().any(|v| v.salarie == m.cle && v.papier == **p));
        if coches.is_empty() {
            return Err(refus(format!("{} : le papier coché n'existe pas pour ce mois. Rien n'est parti.", nom_de_la_paie(paies, &m.cle))));
        }
        let du = |p: &PapierDuMois| match choix.restes.get(&m.cle) {
            Some(restes) => restes.contains(p),
            None => !choix.a_jour.contains(&m.cle),
        };
        let laisses: Vec<PapierDuMois> = autres.into_iter().filter(|p| *p != PapierDuMois::Aer && du(p)).collect();
        if choix.renvois.contains_key(&m.cle) && !laisses.is_empty() {
            return Err(refus(format!("{} : ses documents corrigés partent ensemble. Rien n'est parti.", nom_de_la_paie(paies, &m.cle))));
        }
        part.seuls.insert(m.cle.clone(), coches);
        part.laisses.insert(m.cle, laisses);
    }
    Ok(part)
}

/// Ce que l'ecran et l'acte disent d'un salarie dont ce qui a change ne se lit pas.
fn empeche_dit(nom: &str, phrase: &str) -> String {
    format!("{} : ses documents corrigés ne partent pas, ce qui a changé ne se lit pas. {}", nom, phrase)
}

/// CE QUI A CHANGE POUR UN SALARIE dont les documents du mois sont partis et dont un bulletin est a refaire : ce que
/// le courriel de renvoi dit (`envoi::ce_qui_a_change`), ou la phrase du refus qui empeche de le lire ; un empechement
/// ne fait jamais un renvoi et ne s'ecrit dans aucun courriel.
enum CeQuiAChange {
    Change(Vec<String>),
    Empeche(String),
}

/// Les bulletins a refaire du mois (`bulletins_a_refaire`), et si le mois se corrige ailleurs quand il a fallu le lire
/// (`declarations::produire_regularisations::se_corrige_ailleurs`, lu au premier bulletin a refaire, une fois).
struct BulletinsARefaire {
    par_salarie: HashMap<IdSalarie, CeQuiAChange>,
    clos: Option<bool>,
}

/// Les salaries de `mois` dont un engagement a un bulletin a refaire (la paie de ce mois a change depuis la version sur
/// laquelle ses documents sont partis, `engagement::etats::a_refaire`), et ce qui a change pour chacun
/// (`ce_qui_a_change_pour`). Un salarie qui a plusieurs engagements valides dans le mois nomme chacun par son contrat :
/// chaque net dit est celui d'un contrat. Un engagement dont ce qui a change ne se lit pas (son bulletin a refaire
/// compris) empeche son salarie (`CeQuiAChange::Empeche`), et les autres se lisent ; seule une panne remonte
/// (`Echec::refuse_un_mois`). Seuls ceux de `parmi` se lisent. `journal` : ou se lit ce que le bulletin
/// parti a imprime.
fn bulletins_a_refaire(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, journal: &envois::journal::Journal, parmi: &[IdSalarie],
) -> R<BulletinsARefaire> {
    let departs = &journal.departs;
    let mut clos: Option<bool> = None;
    let etats = engagement::etats::tels_qu_ecrits(ctx, mois, departs)?;
    let mut valides: HashMap<&IdSalarie, usize> = HashMap::new();
    for v in etats.iter().filter_map(|e| e.valide()) {
        if let Some(c) = &v.objet().carte().salarie {
            *valides.entry(c).or_default() += 1;
        }
    }
    let mut par_salarie: HashMap<IdSalarie, CeQuiAChange> = HashMap::new();
    for v in etats.iter().filter_map(|e| e.valide()) {
        let Some(cle) = v.objet().carte().salarie.as_ref().filter(|s| parmi.contains(s)) else { continue };
        let contrat = v.objet().carte().numero.clone();
        let nomme = |f: String| match (&contrat, valides.get(cle).is_some_and(|n| *n > 1)) {
            (Some(n), true) => format!("contrat n° {} : {}", n, f),
            _ => f,
        };
        let lu = match ce_qui_a_change_pour(ctx, compagnie, v, journal, mois, &mut clos) {
            Ok(None) => continue,
            Ok(Some(faits)) => CeQuiAChange::Change(faits.into_iter().map(nomme).collect()),
            Err(e) if e.refuse_un_mois() => CeQuiAChange::Empeche(nomme(e.phrase)),
            Err(e) => return Err(e),
        };
        // Un engagement empeche empeche son salarie : ses autres changements ne partent pas sans lui.
        let siens = par_salarie.remove(cle);
        par_salarie.insert(cle.clone(), match (siens, lu) {
            (None, lu) => lu,
            (Some(CeQuiAChange::Change(mut a)), CeQuiAChange::Change(b)) => {
                a.extend(b);
                CeQuiAChange::Change(a)
            }
            (Some(CeQuiAChange::Empeche(a)), CeQuiAChange::Empeche(b)) => CeQuiAChange::Empeche(format!("{} {}", a, b)),
            (Some(CeQuiAChange::Empeche(p)), CeQuiAChange::Change(_)) | (Some(CeQuiAChange::Change(_)), CeQuiAChange::Empeche(p)) => CeQuiAChange::Empeche(p),
        });
    }
    Ok(BulletinsARefaire { par_salarie, clos })
}

/// Les departs tels qu'ils etaient quand les documents de `mois` sont partis sur la version `n` de l'engagement
/// (`cle`, `numero`) : le journal jusqu'a la ligne de cet envoi (`envois::journal::departs_des_lignes`, comme
/// `gestes::depart::refaire_les_documents`). Le prelevement que le bulletin parti a imprime se lit dans ces departs.
fn departs_a_l_envoi_des_documents(
    journal: &envois::journal::Journal, cle: &IdSalarie, numero: &engagement::numeros::NumeroContrat, mois: Mois, n: engagement::stock::VersionDeLEngagement,
) -> R<engagement::departs::Departs> {
    let parti = journal.departs.de(cle, numero).iter().rev().find(|d| d.envoi == engagement::departs::Envoi::Documents && d.mois == Some(mois) && d.version == n);
    let ligne = parti.and_then(|d| {
        journal.lignes.iter().rposition(|l| l.documents().is_some() && l.quand() == d.le && l.versions().into_iter().flatten().any(|x| x.salarie == *cle && x.numero == *numero && x.version == n))
    });
    let Some(rang) = ligne else {
        return Err(socle::refus!(socle::du_logiciel!("L'envoi des documents de ce mois sur la version {} de cet engagement ne se trouve pas dans le journal."), n));
    };
    Ok(envois::journal::departs_des_lignes(&journal.lignes[..=rang]))
}

/// CE QUI A CHANGE DANS LA PAIE DE `mois` de l'engagement valide `v` depuis la version sur laquelle ses documents sont
/// partis, tel que le bulletin refait l'imprime : les bornes du contrat (`engagement::versions::depuis`), les lignes de
/// remuneration dont le montant change (`documents::bulletin::lignes_changees`), puis ses nets : ceux du rectificatif
/// qui porte l'ecart quand le mois se corrige ailleurs (`clos`, lu au premier bulletin a refaire et garde pour les
/// suivants ; le meme calcul que le bulletin, `gestes::depart::ecart_avec_le_bulletin_parti`), sinon le net a payer
/// apres impot, chaque paie au prelevement que son bulletin imprime (`documents::prelevement::des_paies`) : la paie
/// partie au prelevement des departs d'alors (`departs_a_l_envoi_des_documents`), la presente a celui d'aujourd'hui.
/// `None` : son bulletin n'est pas a refaire.
fn ce_qui_a_change_pour(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &engagement::etats::Valide, journal: &envois::journal::Journal, mois: Mois, clos: &mut Option<bool>,
) -> R<Option<Vec<String>>> {
    let departs = &journal.departs;
    let depuis = engagement::etats::a_refaire(ctx, compagnie, v, departs)?.into_iter().find_map(|a| match a {
        engagement::etats::ARefaire::Bulletin { mois: m, depuis } if m == mois => Some(depuis),
        _ => None,
    });
    let Some(n) = depuis else { return Ok(None) };
    let clos = match *clos {
        Some(c) => c,
        None => *clos.insert(declarations::produire_regularisations::se_corrige_ailleurs(ctx, departs, mois)?),
    };
    let mut faits = engagement::versions::depuis(ctx, v, n)?;
    let presente = v.version().ok_or_else(|| socle::refus!(socle::du_logiciel!("La validation de cet engagement ne porte pas son numéro de version.")))?;
    let paie = |x| engagement::etats::paie_de_la_version_n(ctx, compagnie, v.objet(), x, mois);
    let (avant, apres) = (paie(n)?, paie(presente)?);
    let mut lignes = documents::bulletin::lignes_changees(ctx, avant.as_ref(), apres.as_ref())?;
    if let (Some(a), Some(p)) = (&avant, &apres) {
        if clos {
            let ecart = crate::gestes::depart::ecart_avec_le_bulletin_parti(ctx, compagnie, v, departs, mois, p, a)?;
            lignes.extend(documents::bulletin::nets_du_rectificatif(&ecart));
        } else {
            // Une paie sans bulletin (un mois sans paie) n'a pas de prelevement ; une paie qui en a un bulletin et pas
            // de prelevement ecrit se refuse (`prelevement::des_paies`).
            let pas = |x: &engagement::calcul::Paie, d: &engagement::departs::Departs| -> R<Option<droit::pas::Versement>> {
                Ok(documents::prelevement::des_paies(ctx, compagnie, std::slice::from_ref(x), d)?.into_iter().flatten().next())
            };
            let (cle, numero) = match (&v.objet().carte().salarie, &v.objet().carte().numero) {
                (Some(c), Some(n)) => (c, n),
                _ => return Err(socle::refus!(socle::du_logiciel!("Cet engagement, dont les documents sont partis, ne porte pas son salarié ou son numéro de contrat."))),
            };
            let alors = departs_a_l_envoi_des_documents(journal, cle, numero, mois, n)?;
            if let (Some(pa), Some(pp)) = (pas(a, &alors)?, pas(p, departs)?) {
                lignes.extend(documents::bulletin::net_paye_change(a, &pa, p, &pp));
            }
        }
    }
    faits.extend(lignes.iter().map(documents::bulletin::LigneChangee::dit));
    Ok(Some(faits))
}

/// Le choix, pour le mois `mois`, sur ses paies validees (`crate::documents::charger_le_mois`) : il ne regarde que les
/// salaries de ces paies (celui d'une carte, quand elles ne sont que les siennes).
pub(crate) fn choisir(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, paies: &[engagement::calcul::Paie]) -> R<Choix> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let partis = crate::etapes::documents_partis(ctx, mois, &engagement::etats::tels_qu_ecrits(ctx, mois, &journal.departs)?)?;
    let cles: Vec<IdSalarie> = paies.iter().map(|p| p.salarie.id.clone()).collect();
    let BulletinsARefaire { par_salarie, clos } = bulletins_a_refaire(ctx, compagnie, mois, &journal, &cles)?;
    let mut restent = papiers_restants(ctx, mois)?;
    let mut choix = Choix::default();
    // Ou la correction se declare ne se lit que pour un renvoi, et le mois clos n'est lu qu'une fois.
    let mut declaration: Option<Option<DeclarationDUneCorrection>> = None;
    for (cle, parti) in partis.iter().filter(|(c, _)| cles.contains(c)) {
        let faits = match par_salarie.get(cle) {
            None => {
                match restent.remove(cle) {
                    Some(papiers) => {
                        choix.restes.insert(cle.clone(), papiers);
                    }
                    None => {
                        choix.a_jour.insert(cle.clone());
                    }
                }
                continue;
            }
            Some(CeQuiAChange::Empeche(phrase)) => {
                choix.empeches.insert(cle.clone(), phrase.clone());
                continue;
            }
            Some(CeQuiAChange::Change(faits)) => faits,
        };
        let d = match &mut declaration {
            Some(d) => d,
            None => {
                let clos = match clos {
                    Some(c) => c,
                    None => declarations::produire_regularisations::se_corrige_ailleurs(ctx, &journal.departs, mois)?,
                };
                declaration.insert(if clos { Some(declaration_de_la_correction(ctx, compagnie, mois)?) } else { None })
            }
        };
        let envoye_le = parti.quand.jour();
        let changements = envoi::ce_qui_a_change(faits);
        let declaration = d.as_ref().map(|d| d(cle)).into_iter().collect();
        choix.renvois.insert(cle.clone(), envoi::Renvoi { envoye_le, changements, declaration });
    }
    Ok(choix)
}

/// La phrase du courriel de renvoi qui dit ou la correction d'un salarie (par sa cle) sera declaree.
type DeclarationDUneCorrection = Box<dyn Fn(&IdSalarie) -> String>;

/// LA CORRECTION D'UN MOIS DONT L'ANNULE-ET-REMPLACE EST PASSE : le courriel de renvoi ajoute une phrase, la correction
/// sera declaree avec la paie d'un mois suivant. La DSN du mois ne se refait pas (`se_corrige_ailleurs` : sa DSN est
/// partie et l'annule-et-remplace n'est plus admis, ou c'est celle de l'ancien logiciel) ; une correction deja portee
/// par une DSN partie se lit dans ce qui est parti (`corrections_du_mois`), une correction a porter part dans la DSN
/// qui porte le mois (`compagnie::etat_dsn::dsn_qui_porte`). Ne se lit que pour un mois clos (`choisir`) : un mois
/// qui se corrige dans sa propre DSN n'ajoute rien au courriel.
fn declaration_de_la_correction(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<DeclarationDUneCorrection> {
    let porteur = compagnie::etat_dsn::dsn_qui_porte(ctx, mois)?;
    let crate::regularisation::CorrectionsDuMois { a_porter, portees, attendent } = crate::regularisation::corrections_du_mois(ctx, compagnie, mois)?;
    let mut porteurs: HashMap<IdSalarie, Mois> = HashMap::new();
    for c in portees {
        if let Some(par) = c.portee_par {
            porteurs.insert(c.salarie, par);
        }
    }
    // Une correction qui attend une valeur a saisir de nouveau reste a porter.
    for salarie in a_porter.iter().map(|c| &c.salarie).chain(attendent.iter().filter_map(|(s, _)| s.as_ref())) {
        porteurs.remove(salarie);
    }
    let de = crate::regularisation::de_mois_en_clair(mois);
    Ok(Box::new(move |cle: &IdSalarie| {
        format!(
            "Ta paie {} était déjà déclarée : la correction sera déclarée avec la paie {}.\n\n",
            de,
            crate::regularisation::de_mois_en_clair(match porteurs.get(cle) {
                Some(&deja) => deja,
                None => porteur,
            })
        )
    }))
}

/// La saisie du mois, la boite, la preuve (`preuve` : un envoi ; `None` : ce qui partirait, sans rien envoyer), puis les
/// documents et les messages. Une boite absente se voit avant la preuve ; une preuve refusee n.ecrit rien. Rien n.est parti.
pub(crate) fn preparer_envoi(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salaries: Option<Vec<IdSalarie>>, papiers: Option<&[PapierVoulu]>, preuve: Option<&Preuve>, ouvrir: Ouvrir) -> R<EnvoiPrepare> {
    let debut = std::time::Instant::now();
    let choisis = salaries_choisis(salaries, papiers)?;
    let seulement = choisis.as_deref();
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    // Les salaries coches seuls se lisent : un envoi parti de la boite d'une carte ne calcule que lui.
    let (paies, de_cote) = charger_le_mois(ctx, compagnie, mois, &departs, seulement)?;
    if paies.is_empty() {
        return Err(erreur(
            Classe::AucunDocument,
            format!("{} : aucun engagement validé, aucun document à envoyer. Rien ne part d'un engagement en saisie.", mois.libelle(Graphie::Accentuee)),
        ));
    }
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?;
    let choix = choisir(ctx, compagnie, mois, &paies)?;
    // LES DOCUMENTS SE FABRIQUENT ICI, pour ceux a qui ils partent : depuis les paies ecrites, a leurs numeros.
    let mut cles: Vec<IdSalarie> = Vec::new();
    for p in &paies {
        if !cles.contains(&p.salarie.id) {
            cles.push(p.salarie.id.clone());
        }
    }
    // UN SALARIE EMPECHE (ce qui a change ne se lit pas) ne part pas, coche ou non, et sa phrase ne s'ecrit dans aucun
    // courriel : l'acte la dit ; les autres partent. Les salaries coches partent, a jour ou non (un renvoi voulu) ;
    // aucun coche dit : ceux qui ne sont pas a jour.
    let cles: Vec<IdSalarie> = match seulement {
        Some(s) => cles.into_iter().filter(|c| s.iter().any(|x| c == x)).collect(),
        None => cles,
    };
    let (cles, mut empeches) = choix.sans_les_empeches(cles, |c| nom_de_la_paie(&paies, c));
    // Un salarie dont le travail du mois n'est pas fini, ou dont le bulletin attend une case (`attentes`), ne part pas
    // encore, coche ou non : l'acte le dit.
    let attendent = attentes(ctx, mois, &departs, Some(&cles), &cles, &paies)?;
    let demandes = cles.clone();
    let (cles, apres) = sans_ceux_d_apres(cles, &attendent, |c| nom_de_la_paie(&paies, c));
    empeches.extend(apres);
    let cles = match seulement {
        Some(_) => cles,
        None => choix.garder(cles, |c| c),
    };
    if cles.is_empty() {
        return Err(match empeches.is_empty() {
            true => refus("Aucun salarié coché. Rien n'est parti."),
            false => personne_ne_part(&attendent, &demandes, &empeches, "Rien n'est parti."),
        });
    }
    // UN SALARIE SANS COURRIEL n'empeche pas les autres : ses documents ne partent pas par courriel, ils s'impriment
    // (`documents-imprimer`) ; les autres partent.
    let (cles, sans): (Vec<IdSalarie>, Vec<IdSalarie>) = cles.into_iter().partition(|c| a_un_courriel(&paies, c));
    let noms_sans = sans.iter().map(|c| nom_de_la_paie(&paies, c)).collect::<Vec<_>>().join(", ");
    if let ([], [premier, ..]) = (cles.as_slice(), sans.as_slice()) {
        return Err(droit::fiche::CaseARemplir::du_salarie(premier, &nom_de_la_paie(&paies, premier), droit::fiche::CaseSalarie::Email).refus(
            Classe::Refuse,
            format!(
                "Pas de courriel pour {} : ses documents ne partent pas par courriel. Imprimez-les pour les remettre en main propre, ou saisissez son courriel. Rien n'est parti.",
                noms_sans
            ),
        ));
    }
    let part = ce_qui_part(ctx, mois, &paies, &choix, papiers, &cles)?;
    // LA PREUVE, puis la boite, AVANT TOUTE FABRIQUE : un mot de passe refuse n'ecrit rien, et le mot de passe tape
    // ouvre le coffre ou la boite se lit (en ligne de commande, rien d'autre ne l'a ouvert).
    let preuve = match preuve {
        Some(p) => {
            Some(Preuve { donnee: Some(verifier_preuve(ctx, Some(p), &demande_documents(ctx, mois)?)?), ..Preuve::default() })
        }
        None => None,
    };
    let client = ouvrir()?;
    let expediteur = expediteur_de(client.as_ref())?;
    let signataire = ctx.entreprise.signataire.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Signataire)?.email.portee().map(str::to_lowercase);
    let documents = crate::gestes::depart::fabriquer_documents(ctx, compagnie, mois, &cles, "interface")?;
    let paies_servies: Vec<engagement::calcul::Paie> = paies.iter().filter(|p| cles.contains(&p.salarie.id)).cloned().collect();
    let messages = envoi::preparer_avec(&paies_servies, &ctx.entreprise, mois, &sorties, &choix.renvois, &dues_a_part(&paies_servies)?, &part.pieces())?;
    // Les cles sont deja choisies (plus haut) : leurs messages partent tous.
    let messages: Vec<envoi::Message<IdSalarie>> = messages.into_iter().filter(|m| cles.contains(&m.pour)).collect();
    let mut avertissements: Vec<String> = phrases_de_cote(&de_cote);
    avertissements.extend(empeches);
    avertissements.extend(documents.avertissements.iter().cloned());
    if !sans.is_empty() {
        avertissements.push(sans_courriel_dit(&noms_sans));
    }
    if let Some(signataire) = signataire.filter(|s| *s != *expediteur) {
        avertissements.push(format!(
            "Les messages partiront de {} (la boîte posée), pas de {} (le courriel du signataire, fiche Employeur).",
            expediteur, signataire
        ));
    }
    Ok(EnvoiPrepare { messages, expediteur, avertissements, choix, documents, part, client, preuve, preparation: socle::temps::duree(debut) })
}

/// Ce qui suit la preparation : la PREUVE (le mot de passe du logiciel), l'envoi, le journal. `qui` : la ligne du journal.
pub(crate) fn expedier_envoi(ctx: &Contexte, prepare: EnvoiPrepare, mois: Mois, preuve: &Preuve, qui: &str) -> R<DocumentsEnvoyes> {
    let EnvoiPrepare { messages, expediteur, avertissements, choix, documents, part, mut client, preuve: verifiee, preparation } = prepare;
    let preuve = match &verifiee {
        Some(p) => p,
        None => preuve,
    };
    // LA VERSION SUR LAQUELLE ILS PARTENT, engagement par engagement des salaries servis.
    let servis: Vec<&IdSalarie> = messages.iter().map(|m| &m.pour).collect();
    let versions = journal::versions_du_mois(ctx, mois, &envois::journal::lu(&ctx.racine)?.departs, |cle, _, _| servis.contains(&cle))?;
    // CE QUI SERT APRES L'ACTE SE CALCULE AVANT LUI : une fois les courriels partis, rien ne peut plus echouer avant que
    // les numeros et la ligne du journal ne s'ecrivent. Ce que chaque salarie servi recoit : ses pieces, et si c'est un
    // renvoi ; son nom a l'ecran.
    let recus: Vec<journal::Servi> = messages
        .iter()
        .map(|m| {
            Ok(journal::Servi {
                nom: Some(m.nom.clone()),
                pieces: m.pieces.iter().map(|p| NomDeFichier::du(p)).collect::<R<_>>()?,
                resume: std::marker::PhantomData,
                renvoi: choix.renvois.contains_key(&m.pour),
                laisses: part.laisses(&m.pour, mois)?,
                cle: m.pour.clone(),
            })
        })
        .collect::<R<_>>()?;
    let noms: Vec<String> = messages.iter().zip(&recus).map(|(m, r)| nom_a_l_ecran(ctx, &r.cle, &m.nom)).collect();
    // LA DUREE DE CHAQUE ETAPE (le journal dit ou va le temps d'un envoi).
    let t_preuve = std::time::Instant::now();
    verifier_preuve(ctx, Some(preuve), &demande_documents(ctx, mois)?)?;
    let mot_de_passe = socle::temps::duree(t_preuve);
    crate::envois_en_fond::partir(ctx, || {
        Ok(crate::envois_en_fond::EnvoiQuiPart {
            quoi: format!("Documents {} ({})", socle::texte::de(&mois.libelle(Graphie::Accentuee)), socle::ecran::compte(messages.len(), "salarié", "salariés")),
            place: crate::envois_en_fond::PlaceDeLEnvoi::Etape {
                mois,
                etape: crate::etapes::QuelleEtape::Documents,
                part: crate::envois_en_fond::CeQuiPartDeLEtape::Salaries(messages.iter().map(|m| m.pour.clone()).collect()),
            },
            refaire: Some(crate::etapes::refaire_les_documents(mois)),
            avertissements: avertissements.clone(),
        })
    })?;
    let t_envoi = std::time::Instant::now();
    let envoye = envoi::envoyer_suivi(&messages, &expediteur, client.as_mut(), None, None);
    let durees = journal::Durees { preparation, mot_de_passe, envoi: socle::temps::duree(t_envoi) };
    let le_mois = Some(mois);
    let detail = |servis: &[journal::Servi]| journal::DetailDocuments {
        salaries: servis.to_vec(),
        remise: documents::ModeDeRemise::Courriel,
        expediteur: Some(expediteur.clone()),
        durees_ms: Some(durees.clone()),
        partis: None,
        echec_a: None,
    };
    let partis = match envoye {
        Ok(p) => p,
        Err(e) => {
            // CE QUI A ATTEINT LE SALARIE EST PARTI : les messages partent dans l'ordre, les premiers sont servis. Leurs
            // numeros, et seulement les leurs, s'ecrivent d'abord ; la ligne porte ensuite la version de leurs
            // engagements, et seulement les leurs.
            let n = e.partis.len().min(messages.len());
            let mut versions_servies = Vec::new();
            if n > 0 {
                let cles: Vec<&IdSalarie> = recus[..n].iter().map(|r| &r.cle).collect();
                documents.engager_servis(ctx, mois, &cles)?;
                versions_servies = versions.iter().filter(|v| cles.contains(&&v.salarie)).cloned().collect();
            }
            noter_echec_d_envoi(ctx, journal::Ligne::Documents, le_mois, qui, &e.partis, &e.echoue, &e.echec.phrase, detail(&recus[..n]), Some(versions_servies))?;
            return Err(e.echec);
        }
    };
    // LES DOCUMENTS SONT PARTIS : leurs numeros s'ecrivent dans les paies des engagements, puis la ligne du journal dit
    // qu'ils sont partis, et sur quelle version.
    documents.engager(ctx, mois)?;
    let reponse = format!("{} message(s) envoyé(s)", partis.len());
    noter(ctx, journal::Ligne::Documents(par_courriel(le_mois, qui, true, &en_liste(&partis, ", "), &reponse, detail(&recus), Some(versions))))?;
    Ok(DocumentsEnvoyes {
        phrase: socle::phrase!("Documents {} envoyés à {} : {}.", socle::texte::de(&mois.libelle(Graphie::Accentuee)), socle::ecran::compte(partis.len(), "salarié", "salariés"), noms.join(", ")),
        titre: "Documents aux salariés",
        partis,
        avertissements,
    })
}

/// La fiche du salarie `cle`, telle que ses paies du mois la portent, a-t-elle un courriel ?
fn a_un_courriel(paies: &[engagement::calcul::Paie], cle: &IdSalarie) -> bool {
    paies.iter().any(|p| p.salarie.id == *cle && p.salarie.email.is_some())
}

/// « NOM Prenom » du salarie `cle`, lu dans ses paies du mois (`cle` est celle d'une de ces paies).
fn nom_de_la_paie(paies: &[engagement::calcul::Paie], cle: &IdSalarie) -> String {
    paies.iter().find(|p| p.salarie.id == *cle).map(|p| nom_du_salarie(&p.salarie)).into_iter().collect()
}

/// Ce que l'envoi dit de ceux qui n'ont pas de courriel : leurs documents ne sont pas partis, ils s'impriment.
fn sans_courriel_dit(noms: &str) -> String {
    format!(
        "Pas de courriel dans la fiche de {} : ses documents ne partent pas par courriel. Imprimez-les pour les remettre en main propre, ou saisissez son courriel dans sa fiche.",
        noms
    )
}

/// Ceux a qui les documents du mois sont a faire partir (`choisir`) et qui n'ont pas de courriel dans leur fiche : leurs
/// documents s'impriment. Leur cle, et leur nom.
pub(crate) fn sans_courriel(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<Vec<(IdSalarie, String)>> {
    let (paies, _) = charger_le_mois(ctx, compagnie, mois, &envois::journal::lu(&ctx.racine)?.departs, None)?;
    let mut cles: Vec<IdSalarie> = Vec::new();
    for p in &paies {
        let c = p.salarie.id.clone();
        if !cles.contains(&c) {
            cles.push(c);
        }
    }
    let choix = choisir(ctx, compagnie, mois, &paies)?;
    Ok(cles.into_iter().filter(|c| !choix.a_jour.contains(c) && !choix.empeches.contains_key(c) && !a_un_courriel(&paies, c)).map(|c| { let nom = nom_de_la_paie(&paies, &c); (c, nom) }).collect())
}

