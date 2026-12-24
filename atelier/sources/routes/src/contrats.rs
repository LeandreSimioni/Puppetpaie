//! Les routes des contrats : ce que le contrat a signer et l'avenant montrent, les envoyer a la signature ou les
//! imprimer, les relancer, les noter revenus signes, et les pieces parties d'un engagement.
//!
//! Chaque charge et chaque reponse est une forme declaree ici, lue une fois a la porte (`enveloppe::Charge::lire`) ;
//! l'horloge d'une compagnie fictive et la releve des signatures appellent les memes fonctions, sur les memes formes.

use droit::fiche::Lue as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};

use compagnie::preuve::{verifier_preuve, Preuve};
use crate::gestes::signature::{Choisis, Cible, ContratNomme, ContratSigneDit, ContratsEnvoyes, DejaParti, Impression, Repris, UnAvenant};
use crate::catalogue::{Acte, Ecran, Fiche, Forme, Place, Refus, Route, CASE_EXIGEE, ILLISIBLE, MANQUE, OPERATION};
use crate::declaration::{charge, dit, legendes, Legende, ParSaForme, ValeurDeLaCharge};
use crate::documents::{client_courriel, refus, Ouvrir};
use crate::etapes::Moteur;
use compagnie::INTERFACE;
use crate::Encart;
use socle::ecran::Pastille;

/// Ce que chaque route de ce module rend porte sa phrase.
macro_rules! dites {
    ($($t:ty),*) => {$(
        impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        }
    )*};
}
dites!(ApercuSignature, ApercuAvenant, PapierVu, PiecesParties, SignaturesDemandees, Imprimes, NoteRecue, NotesRecues, VersionsDuContrat, Revenue);
use droit::contexte::{Contexte, IdSalarie};
use droit::fiche::ValeurDeCase;
use engagement::numeros::{NumeroContrat, NumeroDAvenant};
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use envois::etats;
use envois::journal::{self, AvenantParti, ArticleModifie, ContratParti};
use envois::releve_signatures::ReleveDite;
use socle::date::{Jour, PeriodeOuverte};
use socle::paris::{InstantOuJour, Moment};
use socle::echec::{erreur, Classe, R};
use socle::fichiers::NomDeFichier;
use socle::mois::Mois;


const CONTRATS: Legende = dit("Contrats", "les contrats choisis : [{salarie, debut, numero}]");
const AVENANTS: Legende = dit("Avenants", "les avenants cochés : [{salarie, debut, numero, mois, effet}]");
const DEBUT: Legende = dit("Début de l'engagement", "le premier jour de l'engagement, AAAA-MM-JJ");
/// LA REPONSE « NON » A LA QUESTION DU PAPIER IMPRIME (`QuestionDuPapier`) : le papier remis en main propre qui attend n'a
/// pas ete signe, il se refait. Sans elle, un papier qui pose sa question ne se refait pas.
const NON_SIGNES: Legende = dit("Papiers non signés", "les contrats dont le papier imprimé qui attend n'a pas été signé : il se refait ; [{salarie, debut, numero}]");
/// Un contrat ecrit refuse de se faire quand une case qu'il appelle est vide : elle se dit dans la saisie de l'engagement.
const CONTRAT_ECRIT: Refus = Refus {
    classe: Classe::Refuse,
    corriger: "ce que la phrase dit ; une case du contrat écrit vide (parmi `carte.cases` de sa paie dans la route apercu) se remplit sur la carte de l'engagement (enregistrer-saisie), puis modifier-engagement ; rien n'est écrit",
};

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::SignatureApercu,
        geste: "Relever la boîte liée, puis montrer les contrats du mois et leur signature.",
        charge: &ChargeApercuSignature::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "un écran qui s'ouvre en boîte : titre (et le mois), fermer, mois ; encarts (la signature d'un clic, ou pourquoi rien ne part et où poser la signature de l'employeur ; une compagnie fictive ; ce qui empêche de lire les contrats et les incidents du relevé ; un avenant parti qui n'est plus à signer ; comment la liste se lit ; rien à faire partir) ; rangs, un par contrat du mois qui se fait signer ici (titre : son nom et sa période ; pastille : où en est son papier, à faire signer, à refaire signer, envoyé ou imprimé et son jour, signé et son jour, ou la question d'un papier imprimé, « pas de courriel : à imprimer » quand il manque ; gestes : voir le papier tel qu'il partirait, papier-apercu ; actions : ouvrir le papier parti ou signé, piece-partie, et ses autres versions, versions-du-contrat ; coche : sa case, quand il a une part dans un bouton du bas ou pose sa question, cle, cochee d'avance quand il est à envoyer, part (ce qu'il ajoute, coché, à chaque bouton du bas, case par case : contrats, avenants, renvois, recus, retires), question (un papier imprimé qui se refait : titre, texte, question, et ses réponses, chacune son libellé, puis l'étape qu'elle fait d'abord, ou la part qu'elle ajoute)) ; gestes (les boutons du bas, chacun sur les contrats cochés, chacune de ses cases remplie de leur part : noter signé et noter non signé par contrat-recu, imprimer par contrats-imprimer, envoyer / réenvoyer à la signature par demander-signature, quand la boîte et la signature de l'employeur sont posées, principal, demande du mot de passe ; chacun route, charge, libellé, rang, cases, valeurs) ; releve (la boîte liée : le relevé fait à l'ouverture, attendues, recues, incidents, resume ; les signatures arrivées sont dans l'état des contrats, leur phrase en tête des phrases)",
        refus: &[MANQUE, ILLISIBLE, CASE_EXIGEE],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Boite(Place::Paie),
    },
    // Avant `demander-signature` : son exemple regarde le contrat qui partirait, que celui de `demander-signature` fait
    // partir (les exemples se jouent dans l'ordre du catalogue).
    Fiche {
        route: Route::PapierApercu,
        geste: "Montrer le PDF du contrat ou de l'avenant qui partirait, avant l'envoi.",
        charge: &ChargePapier::CHARGE,
        exemple: r#"{"mois":"2026-11","contrats":[{"salarie":"FULLER","debut":"2026-11-27"}]}"#,
        rend: "phrase, a_regarder (le PDF, dans le dossier des aperçus, celui des aperçus des modèles, hors des sorties du mois ; rien n'est parti, rien n'est noté), apres (garder : l'écran reste)",
        refus: &[Refus { classe: Classe::Refuse, corriger: "un seul papier, un contrat ou un avenant que signature-apercu rend à envoyer" }, MANQUE, ILLISIBLE, CASE_EXIGEE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::DemanderSignature,
        geste: "Faire signer par courriel les contrats et avenants cochés, même imprimés.",
        charge: &ChargeSignature::CHARGE,
        exemple: r#"{"mois":"2026-11","contrats":[{"salarie":"FULLER","debut":"2026-11-27"}]}"#,
        rend: "phrase (un contrat ou un avenant qu'un courriel a déjà demandé part en rappel, et elle le dit), titre (contrats, avenants, ou les deux), partis, contrats (les contrats et les avenants partis, tels que le journal les note), avertissements (ceux sans courriel), signatures (compagnie fictive : revenues aussitôt)",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain au moment de l'envoi ; rien n'est parti" },
            Refus { classe: Classe::BoiteAbsente, corriger: "poser la boîte courriel (Configuration, Mots de passe), ou imprimer" },
            Refus { classe: Classe::Refuse, corriger: "ce que la phrase dit : sans signature de l'employeur, la poser (Configuration, Signature & tampon), ou imprimer ; la boîte courriel qui n'a pas pu se relever : réessayer quand elle répond ; un contrat signé qui dit déjà tout : rien à envoyer ; rien n'est parti" },
            CONTRAT_ECRIT,
            MANQUE,
            CASE_EXIGEE,
        ],
        acte: Acte::Engage,
        phrase: 600,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::PiecesParties,
        geste: "Lister ce qui est parti pour un contrat : DPAE, contrat envoyé, signé, preuve.",
        charge: &ChargePieces::CHARGE,
        exemple: r#"{"mois":"2026-11","salarie":"FULLER","numero":"FU1.26.01","acte":"contrat-signature"}"#,
        rend: "la boîte du carré de l'acte, un écran qui s'ouvre en boîte : phrase (chaque pièce partie et son jour), titre, fermer ; encarts (un contrat qui n'est plus le bon) ; rangs : d'abord celui du carré, quand le mois montre l'engagement (dit : son spectacle ou la nature de son contrat, sa période, et, quand rien n'est parti, ce qui se dit sans pièce ; etat : la phrase du carré ; dossiers : celui d'un contrat signé ailleurs, ce qu'on y dépose et ce qui l'ouvre ; actions : ses gestes, chacun son libellé, son survol (titre), sa route, sa charge et son rang), ou, quand il manque de quoi calculer l'état du mois, son etat dit ce qui manque et les pièces se montrent quand même ; puis un rang par fichier parti, lu au journal : titre (ce qu'il est), dit (quand ; pour une DPAE, ce qu'elle a déclaré pour ce salarié, relu du fichier : quand elle a été écrite, l'embauche et son contrat, son NIR ou son absence, ou que le fichier ne se relit pas ou ne le déclare pas ; et absente : la phrase d'un fichier qui n'est plus là), actions (Ouvrir, le geste second qui ouvre la pièce telle qu'elle est partie)",
        refus: &[MANQUE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::AvenantApercu,
        geste: "Montrer l'avenant d'un contrat : ce qui change, par article ou en clair.",
        charge: &ChargeAvenant::CHARGE,
        exemple: r#"{"salarie":"FULLER","debut":"2026-11-27","numero":"FU1.26.01"}"#,
        rend: "un écran qui s'ouvre en boîte : titre (le contrat comme l'avenant le nomme), fermer, se_ferme_apres_un_geste (l'avenant parti, la boîte se ferme) ; encarts (ce que l'avenant change ; celui qu'il remplace ; sans signature de l'employeur, pourquoi rien ne part) ; rangs : le contrat (titre : son salarié, son spectacle, sa période ; dit : signé, envoyé ou signé hors du logiciel, et chaque avenant déjà parti ; dossiers : celui du PDF d'un contrat signé hors du logiciel ; actions : ce qui est parti, pieces-parties, aucune sans numéro), puis une modification chacun (titre : l'article ; dit : l'ancien texte et le nouveau, cités, ou ce qui change en clair) ; cases (avenants : l'avenant et sa date d'effet, proposée d'abord ; aucune sans envoi) ; gestes, qui prennent la case : voir l'avenant tel qu'il partirait (papier-apercu ; aucun quand rien ne change), l'envoyer (demander-signature, principal, demande du mot de passe ; aucun quand rien ne change, sans boîte courriel ou sans signature de l'employeur)",
        refus: &[Refus { classe: Classe::Refuse, corriger: "le salarié, le début et le numéro d'un contrat signé, ici ou hors du logiciel (un contrat parti pas signé se refait)" }, MANQUE, ILLISIBLE, CASE_EXIGEE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::ContratsImprimer,
        geste: "Réunir en un PDF les contrats et avenants cochés, à remettre en main propre.",
        charge: &ChargeImprimer::CHARGE,
        exemple: r#"{"mois":"2026-11","contrats":[{"salarie":"SVOBODA","debut":"2026-11-02"}]}"#,
        rend: "phrase, fichier_ecrit (le PDF à imprimer, dans sorties/<mois>/envoi/ : son chemin, son adresse, qui se télécharge, et son dossier, qui s'ouvre ; à savoir : ce qui ne part pas), fichiers (chaque pièce partie), contrats et avenants partis",
        refus: &[CONTRAT_ECRIT, MANQUE, CASE_EXIGEE],
        acte: Acte::Ecrit,
        phrase: 0,
        // `signature-apercu` la rend en geste.
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::ContratRecu,
        geste: "Noter des papiers (contrat ou avenant) revenus signés, ou pas signés.",
        charge: &ChargeRecu::CHARGE,
        exemple: r#"{"mois":"2026-11","recus":[{"salarie":"FULLER","debut":"2026-11-27"}]}"#,
        rend: "phrase, notes (chacune : phrase, salarie, debut, recu)",
        refus: &[OPERATION, MANQUE],
        acte: Acte::Ecrit,
        phrase: 200,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::VersionsDuContrat,
        geste: "Montrer les versions d'un contrat et les papiers partis sur chacune.",
        charge: &ChargeVersions::CHARGE,
        exemple: r#"{"mois":"2026-11","salarie":"FULLER","debut":"2026-11-27","numero":"FU1.26.01"}"#,
        rend: "un écran qui s'ouvre en boîte, par-dessus la boîte des contrats d'où on l'ouvre : phrase, titre, fermer ; rangs, la frise des versions, de la plus ancienne à la présente : chaque version (titre ; dit : son jour, les changements depuis la précédente, ce qui est parti d'autre sur elle (DPAE, documents, DSN, signalement), ou, sur celle qui vaut, qu'elle est celle d'aujourd'hui ; actions : revenir, le geste qui y fait revenir la carte), puis chaque papier parti sur elle (sa pastille ; actions : réimprimer, noter signé ou pas signé) ; une version où aucun terme ne change ne se montre pas, ses papiers et ce qui est parti sur elle vont à la précédente",
        refus: &[Refus { classe: Classe::Refuse, corriger: "le salarié, le début et le numéro d'un contrat validé" }, MANQUE],
        acte: Acte::Lit,
        phrase: 600,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::RevenirALaVersion,
        geste: "Remettre sur la carte ce que disait une version du contrat.",
        charge: &ChargeRevenir::CHARGE,
        exemple: r#"{"mois":"2026-11","salarie":"FULLER","debut":"2026-11-27","numero":"FU1.26.01","version":1}"#,
        rend: "phrase : la carte du mois reprend la version, en brouillon ; « Modifier l'engagement » l'enregistre",
        refus: &[Refus { classe: Classe::Refuse, corriger: "un contrat validé, une version qu'il a et qui garde sa saisie, un mois où elle a une carte" }, OPERATION, MANQUE],
        acte: Acte::Ecrit,
        phrase: 200,
        ecran: Ecran::Geste(Place::Paie),
    },
];

// ------------------------------------------------------------------ les charges

/// Un contrat que la page vise : son salarie, son premier jour, et son numero, qui distingue deux contrats du meme jour
/// (absent : tous ceux de ce salarie a ce jour ; un numero se lit tel que la norme l'ecrit, `""` se refuse).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContratVise {
    pub(crate) salarie: droit::contexte::IdSalarie,
    pub(crate) debut: Jour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) numero: Option<NumeroContrat>,
}

impl ContratVise {
    fn cible(&self) -> Cible {
        (self.salarie.clone(), self.debut.iso(), self.numero.clone())
    }
}

/// Un avenant coche : le contrat qu'il modifie (son salarie, son premier jour, son numero, tel que `signature-apercu` le
/// rend), le mois de l'ecran (ou se lit un contrat signe hors du logiciel), sa date d'effet (celle de l'apercu sinon).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AvenantVoulu {
    pub(crate) salarie: droit::contexte::IdSalarie,
    pub(crate) debut: Jour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) numero: Option<NumeroContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mois: Option<Mois>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) effet: Option<Jour>,
}

/// LES PARTIES D'UN AVENANT VOULU QUI SE SAISISSENT : sa date d'effet (celle que l'apercu propose d'abord) ; le reste
/// designe le contrat, et se garde tel que la route l'a rendu.
const PARTIES_D_UN_AVENANT: &[crate::catalogue::Partie] =
    &[crate::catalogue::Partie { cle: "effet", libelle: crate::catalogue::Affiche::new("Date d'effet de l'avenant"), forme: Forme::Date, toujours: true }];

/// Dans une charge, un contrat vise se dit d'un objet ; un avenant voulu, d'une valeur faite de parties (les avenants
/// coches, des rangees).
impl ValeurDeLaCharge<ParSaForme> for ContratVise {
    const FORME: Forme = Forme::Objet;
}
impl ValeurDeLaCharge<ParSaForme> for AvenantVoulu {
    const FORME: Forme = Forme::Parties(PARTIES_D_UN_AVENANT);
}

charge! {
    motdepasse = crate::declaration::dit("Mot de passe du logiciel", "le mot de passe du logiciel ; sans lui, le moteur le demande à un humain");
    /// La charge de `demander-signature` : le mois, les contrats choisis (`contrats` ; `salaries` : tous les contrats de
    /// ces salaries ; rien : tous ceux du mois), les avenants coches ; absents, ils ne sont pas demandes. Ce qui part en
    /// rappel, et le contrat qui se refait (parti, pas signe, et change depuis), le journal le dit, pas la charge. Le mot de passe du logiciel tape pour l'envoi
    /// est a l'enveloppe.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeSignature {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) contrats: Option<Vec<ContratVise>> = CONTRATS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) avenants: Option<Vec<AvenantVoulu>> = AVENANTS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) salaries: Option<Vec<droit::contexte::IdSalarie>> = dit("Salariés", "tous les contrats de ces salariés"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) non_signes: Option<Vec<ContratVise>> = NON_SIGNES,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) renvois: Option<Vec<IdSalarie>> = dit("Renvois", "les salariés dont le contrat signé du mois leur est renvoyé par courriel"),
    }
}

impl ChargeSignature {
    /// Les contrats de `mois` choisis par `contrats`.
    pub(crate) fn des_contrats(mois: Mois, contrats: Vec<ContratVise>) -> ChargeSignature {
        ChargeSignature { mois, contrats: Some(contrats), avenants: None, salaries: None, non_signes: None, renvois: None }
    }

    /// LE PAPIER IMPRIME QUI ATTEND LE CONTRAT `x` N'A PAS ETE SIGNE : la reponse « Non » a sa question (`non_signes`).
    fn non_signe(&self, x: &ContratASigner) -> bool {
        self.non_signes.iter().flatten().any(|v| v.salarie == x.salarie && v.debut == x.contrat.debut() && v.numero.as_ref().is_none_or(|n| Some(n) == x.numero.as_ref()))
    }

    /// Les salaries dont le contrat signe se renvoie ; aucun s'ils ne sont pas dits.
    fn renvois(&self) -> &[IdSalarie] {
        match &self.renvois {
            Some(r) => r,
            None => &[],
        }
    }

    /// Les avenants coches ; aucun s'ils ne sont pas dits.
    pub(crate) fn avenants(&self) -> &[AvenantVoulu] {
        match &self.avenants {
            Some(a) => a,
            None => &[],
        }
    }

    /// Les avenants coches de `mois`.
    pub(crate) fn des_avenants(mois: Mois, avenants: Vec<AvenantVoulu>) -> ChargeSignature {
        ChargeSignature { avenants: Some(avenants), contrats: None, ..ChargeSignature::des_contrats(mois, Vec::new()) }
    }

    /// Ce que la charge choisit parmi les contrats (`Choisis`), sans les papiers ecartes (`ecarter`).
    fn choisis(&self, ecartes: &[ContratVise]) -> Choisis {
        Choisis {
            salaries: self.salaries.clone(),
            contrats: self.contrats.as_ref().map(|l| l.iter().map(ContratVise::cible).collect()),
            ecartes: ecartes.iter().map(ContratVise::cible).collect(),
        }
    }

    /// LE CONTRAT `x` (ou son avenant) PART AVEC CETTE CHARGE : coche dans ses contrats, ses salaries ou ses avenants ; sans
    /// rien de coche, tous les contrats a envoyer partent.
    fn vise(&self, x: &ContratASigner) -> bool {
        let meme = |salarie: &IdSalarie, debut: Jour, numero: Option<&NumeroContrat>| {
            *salarie == x.salarie && debut == x.contrat.debut() && numero.is_none_or(|n| Some(n) == x.numero.as_ref())
        };
        if !self.contrats_choisis() && self.avenants().is_empty() {
            return x.a_envoyer;
        }
        self.contrats.iter().flatten().any(|v| meme(&v.salarie, v.debut, v.numero.as_ref()))
            || self.salaries.iter().flatten().any(|s| *s == x.salarie)
            || self.avenants().iter().any(|a| meme(&a.salarie, a.debut, a.numero.as_ref()))
    }

    /// Des contrats sont expressement choisis (une liste non vide).
    fn contrats_choisis(&self) -> bool {
        self.contrats.as_ref().is_some_and(|l| !l.is_empty()) || self.salaries.as_ref().is_some_and(|l| !l.is_empty())
    }

    /// LA DEMANDE DU MOT DE PASSE avant d'envoyer a la signature ce que la charge choisit : une route qui propose l'envoi
    /// (la boite du mois, l'avenant, la relance) la rend depuis la charge qu'elle propose ; `demander-signature` la pose
    /// depuis la sienne. Un seul salarie se nomme ; plusieurs, ou aucun dit (la boite du mois, ou l'on coche), « choisis »,
    /// avec le mois.
    pub(crate) fn demande(&self, ctx: &Contexte) -> R<compagnie::demande::DemandeDuMotDePasse> {
        let mut qui: Vec<&IdSalarie> = Vec::new();
        for k in self.contrats.iter().flatten().map(|c| &c.salarie).chain(self.salaries.iter().flatten()).chain(self.avenants().iter().map(|a| &a.salarie)) {
            if !qui.contains(&k) {
                qui.push(k);
            }
        }
        let n_contrats = self.contrats.iter().flatten().count() + self.salaries.iter().flatten().count();
        let n_avenants = self.avenants().len();
        let pieces = match (n_contrats, n_avenants) {
            // Rien n'est encore choisi (la boîte où l'on coche) : ce qui sera choisi peut être l'un ou l'autre.
            (0, 0) => "les contrats et avenants",
            (1, 0) => "le contrat",
            (0, 1) => "l'avenant",
            (_, 0) if n_contrats > 0 => "les contrats",
            (0, _) => "les avenants",
            _ => "les contrats et avenants",
        };
        let mois = socle::texte::de(&self.mois.libelle(socle::mois::Graphie::Accentuee));
        let geste = match qui.as_slice() {
            [un] => format!("envoyer à la signature {} de {}", pieces, ctx.nomme(un)),
            _ => format!("envoyer à la signature {} choisis {}", pieces, mois),
        };
        crate::coffre::demande(&ctx.racine, &geste)
    }

    /// UNE CHARGE QUI COCHE UNE LISTE VIDE (`contrats` ou `salaries` donnes vides, sans avenant) : rien n'est choisi.
    fn aucun_coche(&self) -> R<()> {
        let donne = self.contrats.is_some() || self.salaries.is_some();
        if donne && !self.contrats_choisis() && self.avenants().is_empty() && self.renvois().is_empty() {
            return Err(refus("Aucun contrat coché. Rien n'est parti."));
        }
        Ok(())
    }
}

charge! {
    /// La charge de `signature-apercu` : le mois, et les salaries choisis d'ailleurs (le detail d'un engagement) : seuls
    /// leurs contrats sont coches d'abord ; aucun dit, tous ceux a envoyer.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeApercuSignature {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) salaries: Option<Vec<IdSalarie>> = dit("Salariés", "seuls leurs contrats sont cochés d'abord ; tous ceux à envoyer sinon"),
    }
}

charge! {
    /// La charge de `contrats-imprimer` : le mois, les contrats et les avenants coches, et les papiers imprimes qui
    /// attendent et n'ont pas ete signes (`non_signes`).
    #[derive(Debug, Clone)]
    pub(crate) struct ChargeImprimer {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) contrats: Option<Vec<ContratVise>> = CONTRATS,
        pub(crate) avenants: Option<Vec<AvenantVoulu>> = AVENANTS,
        pub(crate) non_signes: Option<Vec<ContratVise>> = NON_SIGNES,
    }
}

impl ChargeImprimer {
    fn signature(self) -> ChargeSignature {
        ChargeSignature { contrats: self.contrats, avenants: self.avenants, non_signes: self.non_signes, ..ChargeSignature::des_contrats(self.mois, Vec::new()) }
    }
}

/// Un papier parti que la page vise : le contrat (son salarie, son premier jour, son numero), ou son avenant (son
/// numero d'avenant).
///
/// Papier noté signé ou pas signé : `contrat-recu`) : ce qui le désigne, le contrat et son avenant ; ce que la route
/// rend, la note de chacun ; une note prête à s'écrire, tout ce qui peut la refuser déjà lu ; `ChargeRecu` ;
/// `NotesRecues` ; `NoteRecue` ; `NotePreparee`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PapierVise {
    pub(crate) salarie: droit::contexte::IdSalarie,
    pub(crate) debut: Jour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) numero: Option<NumeroContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) avenant: Option<NumeroDAvenant>,
}

impl ValeurDeLaCharge<ParSaForme> for PapierVise {
    const FORME: Forme = Forme::Objet;
}

charge! {
    /// La charge de `contrat-recu` : le mois, les papiers revenus signes (`recus`) et ceux dont la note se retire
    /// (`retires`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeRecu {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) recus: Option<Vec<PapierVise>> = dit("Signés", "les papiers revenus signés : [{salarie, debut, numero, avenant}]"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) retires: Option<Vec<PapierVise>> = dit("Pas signés", "les papiers notés signés à tort, dont la note se retire : [{salarie, debut, numero, avenant}]"),
    }
}

impl ChargeRecu {
    /// Un seul papier : noté signe (`recu`), ou sa note retiree.
    pub(crate) fn un(mois: Mois, papier: PapierVise, recu: bool) -> ChargeRecu {
        if recu {
            ChargeRecu { mois, recus: Some(vec![papier]), retires: None }
        } else {
            ChargeRecu { mois, recus: None, retires: Some(vec![papier]) }
        }
    }
}

charge! {
    /// La charge de `avenant-apercu` : le contrat parti (son salarie, son premier jour, son numero) et le mois de l'ecran,
    /// ou se lit un contrat signe hors du logiciel (le mois present sinon).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeAvenant {
        pub(crate) salarie: droit::contexte::IdSalarie = legendes::SALARIE,
        pub(crate) debut: Jour = DEBUT,
        pub(crate) numero: Option<NumeroContrat> = dit("Numéro du contrat", "le numéro du contrat, tel que signature-apercu le rend"),
        pub(crate) mois: Option<Mois> = dit("Mois", "le mois de l'écran, où se lit un contrat signé hors du logiciel (le mois présent sinon)"),
    }
}

charge! {
    /// La charge de `papier-apercu` : le papier qui partirait, un seul, tel que l'envoi le vise (le mois ; le contrat, ou
    /// l'avenant avec sa date d'effet, celle que l'apercu propose sinon) : les memes cases que la charge d'un depart.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargePapier {
        pub(crate) mois: Mois = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) contrats: Option<Vec<ContratVise>> = CONTRATS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) avenants: Option<Vec<AvenantVoulu>> = AVENANTS,
    }
}

/// LE GESTE QUI MONTRE LE PAPIER TEL QU'IL PARTIRAIT (`papier-apercu`) : la route, sa charge, son libelle, et, pour un
/// avenant, la case de sa date d'effet (`avenants`, la meme que celle de l'envoi) ; rien ne part, et sa reponse nomme le
/// PDF a ouvrir.
pub(crate) type GesteDuVoir = crate::imprevus::GesteDeRoute<ChargePapier, crate::SansCharge, crate::SansCharge>;

const VOIR_LE_CONTRAT: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Voir le contrat");
const VOIR_L_AVENANT: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Voir l'avenant");

/// Le papier que la part `part` d'un depart fait partir, tel que `papier-apercu` le montre.
fn papier_du_depart(part: &ChargeSignature) -> ChargePapier {
    ChargePapier { mois: part.mois, contrats: part.contrats.clone(), avenants: part.avenants.clone() }
}

/// Le geste « voir » du papier que la part `part` d'un depart fait partir ; `date_tapee` : l'ecran rend la case de la
/// date d'effet de l'avenant (`avenants`, celle de l'envoi), et le geste la prend.
fn geste_du_voir(part: &ChargeSignature, date_tapee: bool) -> GesteDuVoir {
    let avenant = !part.avenants().is_empty();
    let libelle = if avenant { VOIR_L_AVENANT } else { VOIR_LE_CONTRAT };
    let cases = if avenant && date_tapee { vec![crate::declaration::cle!(ChargePapier, avenants)] } else { Vec::new() };
    GesteDuVoir::avec_cases(Route::PapierApercu, papier_du_depart(part), libelle, cases, crate::SansCharge {}, crate::SansCharge {})
}

/// Ce que rend `papier-apercu` : sa phrase, et le PDF a regarder (`a_regarder` : la page l'ouvre aussitot) ; l'ecran
/// d'ou on le regarde reste tel qu'il est.
#[derive(Debug, Serialize)]
pub(crate) struct PapierVu {
    phrase: Phrase,
    a_regarder: socle::fichiers::CheminRelatif,
    apres: crate::ecran::ApresLeGeste,
}

/// `papier-apercu` : LE PAPIER QUI PARTIRAIT, fait a part, par la fabrication du depart (`signature::contrat_a_part`,
/// `signature::avenant_a_part`) ; l'avenant, celui que l'envoi ferait (`avenants_a_envoyer`, depuis l'etat des contrats
/// du mois). Rien ne part, rien ne se note.
fn papier_apercu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargePapier) -> R<PapierVu> {
    let contrats: Vec<&ContratVise> = c.contrats.iter().flatten().collect();
    let avenants: Vec<&AvenantVoulu> = c.avenants.iter().flatten().collect();
    let (salarie, pdf, quoi) = match (contrats.as_slice(), avenants.as_slice()) {
        ([], [voulu]) => {
            let voulu = AvenantVoulu { mois: Some(c.mois), ..(*voulu).clone() };
            let etats = signature_apercu(ctx, compagnie, c.mois, None)?.contrats;
            let a_envoyer = avenants_a_envoyer(ctx, compagnie, std::slice::from_ref(&voulu), &etats)?;
            let mut pdf = None;
            for (salarie, aa) in &a_envoyer {
                for a in aa {
                    pdf = Some((crate::gestes::signature::avenant_a_part(ctx, compagnie, salarie, a)?, format!("{} au {}", avenant_dit(Some(a.numero)), contrat_dit(a.contrat.as_ref()))));
                }
            }
            let (pdf, quoi) = pdf.ok_or_else(|| refus(format!("Aucun avenant à envoyer au contrat de {} du {}.", ctx.nomme(&voulu.salarie), voulu.debut.jj_mm_aaaa())))?;
            (voulu.salarie.clone(), pdf, quoi)
        }
        ([v], []) => (v.salarie.clone(), crate::gestes::signature::contrat_a_part(ctx, compagnie, c.mois, v.cible())?, contrat_dit(v.numero.as_ref())),
        _ => return Err(refus("Un seul papier se regarde à la fois : un contrat ou un avenant.")),
    };
    let chemin = documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, &pdf)?;
    Ok(PapierVu { phrase: socle::phrase!("{} de {}, tel qu'il partirait : rien n'est parti.", socle::texte::majuscule(&quoi), ctx.nomme(&salarie)), a_regarder: chemin, apres: crate::ecran::ApresLeGeste::Garder })
}

impl ChargeAvenant {
    /// Le numero du contrat vise, s'il est dit.
    fn numero(&self) -> Option<&NumeroContrat> {
        self.numero.as_ref()
    }
}

charge! {
    /// La charge de `pieces-parties` : le mois de l'ecran, le numero du contrat, son salarie (le numero suffit), et
    /// l'acte du carre dont s'ouvre la boite.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargePieces {
        mois: Mois = legendes::MOIS,
        numero: Option<NumeroContrat> = dit("Numéro du contrat", "le numéro du contrat, tel que signature-apercu le rend"),
        salarie: Option<IdSalarie> = dit("Salarié", "la clé de la fiche du salarié ; le numéro suffit"),
        acte: crate::etapes::ActeDuCarre = dit("Acte", "le carré dont s'ouvre la boîte : la DPAE, ou le contrat parti à la signature"),
    }
}

impl ChargePieces {
    /// La boite du carre `acte` du contrat `numero` de `salarie`, sur l'ecran de `mois`.
    pub(crate) fn du_carre(mois: Mois, salarie: IdSalarie, numero: NumeroContrat, acte: crate::etapes::ActeDuCarre) -> ChargePieces {
        ChargePieces { mois, numero: Some(numero), salarie: Some(salarie), acte }
    }
}

// ------------------------------------------------------------------ les reponses

/// Le libelle du geste qui note reçu signe le papier qui attend (`EtatDesPapiers::attend`, son numero d'avenant ; aucun :
/// le contrat) : « Contrat reçu signé », « Avenant n° 1 reçu signé ».
pub(crate) fn libelle_du_recu(avenant: Option<NumeroDAvenant>) -> String {
    match avenant {
        None => "Contrat reçu signé".to_string(),
        Some(n) => format!("{} reçu signé", socle::texte::majuscule(&avenant_dit(Some(n)))),
    }
}

/// Ce qui attend encore, dans une phrase : « le contrat attend sa signature », « l'avenant n° 1 attend sa signature ».
fn attend_dit(avenant: Option<NumeroDAvenant>) -> String {
    match avenant {
        None => "le contrat attend sa signature".to_string(),
        Some(n) => format!("l'{} attend sa signature", avenant_dit(Some(n))),
    }
}

/// Un bouton du bas de la boite qui fait partir les contrats coches : imprimer, ou envoyer a la signature. Ses cases sont
/// remplies de la part de chaque contrat coche (`ecran::CocheDuRang`) ; elles montrent d'abord ce qui est coche a
/// l'ouverture.
pub(crate) type GesteDesContrats = crate::imprevus::GesteDeRoute<ChargeSignature, PartDuContrat, crate::SansCharge>;

/// Un bouton du bas qui note les papiers coches : revenus signes, ou pas signes (la note retiree).
pub(crate) type GesteDesRecus = crate::imprevus::GesteDeRoute<ChargeRecu, PartDuContrat, crate::SansCharge>;

/// LA CHARGE D'UN GESTE DE LA BOITE DES CONTRATS : faire partir (imprimer, envoyer), noter, ou voir le papier tel qu'il
/// partirait.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLaBoite {
    Contrats(ChargeSignature),
    Recus(ChargeRecu),
    Papier(ChargePapier),
}

/// Un geste de la boite des contrats : un bouton du bas, ou celui d'un contrat qui montre son papier.
type GesteDeLaBoite = crate::imprevus::GesteDeRoute<ChargeDeLaBoite, PartDuContrat, crate::SansCharge>;

/// L'ECRAN DE LA BOITE DES CONTRATS : un rang par contrat, qui se coche, et les boutons du bas, qui prennent les coches.
type EcranDeLaBoite = crate::ecran::EcranRendu<ChargeDeLaBoite, droit::fiche::CaseDeFiche, PartDuContrat, crate::SansCharge>;
type RangDeLaSignature = crate::ecran::RangDeLEcran<ChargeDeLaBoite, PartDuContrat, crate::SansCharge>;

/// CE QU'UN CONTRAT COCHE AJOUTE A LA CHARGE DE CHAQUE BOUTON DU BAS, case par case (le nom de la case est celui de la
/// charge) : `contrats` et `avenants` (imprimer, envoyer), `renvois` (envoyer : son exemplaire signe), `recus` (noter
/// signe), `retires` (noter non signe), `non_signes` (la reponse « Non » a la question d'un papier imprime qui se
/// refait). Une case vide ne s'ecrit pas.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct PartDuContrat {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    contrats: Vec<ContratVise>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    avenants: Vec<AvenantVoulu>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    renvois: Vec<IdSalarie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recus: Vec<PapierVise>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    retires: Vec<PapierVise>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    non_signes: Vec<ContratVise>,
}

impl PartDuContrat {
    fn est_vide(&self) -> bool {
        self.contrats.is_empty() && self.avenants.is_empty() && self.renvois.is_empty() && self.recus.is_empty() && self.retires.is_empty() && self.non_signes.is_empty()
    }

    fn ajouter(&mut self, autre: &PartDuContrat) {
        self.contrats.extend(autre.contrats.iter().cloned());
        self.avenants.extend(autre.avenants.iter().cloned());
        self.renvois.extend(autre.renvois.iter().cloned());
        self.recus.extend(autre.recus.iter().cloned());
        self.retires.extend(autre.retires.iter().cloned());
        self.non_signes.extend(autre.non_signes.iter().cloned());
    }
}

const IMPRIMER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Imprimer");
const NOTER_SIGNE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Noter signé");
const NOTER_NON_SIGNE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Noter non signé");
/// Le bouton de la signature : « Envoyer » tant qu'un contrat reste a envoyer, « Réenvoyer » quand tous sont partis.
const ENVOYER_A_LA_SIGNATURE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Envoyer à la signature");
const REENVOYER_A_LA_SIGNATURE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Réenvoyer à la signature");

/// LA QUESTION D'UN PAPIER IMPRIME QUI SE REFAIT, posee par le bouton qui le fait partir (imprimer, envoyer). Signe : il
/// se note signe, par son geste (`contrat-recu`), avant le bouton qui a pose la question ; ce bouton se refait ensuite sur
/// l'etat lu apres la note, ou le changement part en avenant suivant. Pas signe : le contrat va dans la case
/// `non_signes` de la charge du bouton, et le papier se refait.
type QuestionDuPapier = crate::ecran::QuestionDuRang<PartDuContrat>;

/// « le contrat », « l'avenant n° 2 ».
fn papier_dit(avenant: Option<NumeroDAvenant>) -> String {
    match avenant {
        Some(n) => format!("l'{}", avenant_dit(Some(n))),
        None => "le contrat".to_string(),
    }
}

/// LA QUESTION du papier imprime le `le` (le contrat, ou l'avenant `avenant`) du contrat `vise` de `nom` en `mois`, qui
/// se refait ; `base` : le dernier papier signe (`EtatDesPapiers::signe`), dont l'avenant refait repart (aucun : le
/// contrat).
fn question_du_papier(nom: &str, mois: Mois, avenant: Option<NumeroDAvenant>, le: Jour, vise: ContratVise, base: Option<NumeroDAvenant>) -> QuestionDuPapier {
    let ce = papier_dit(avenant);
    // Signe, le changement part en avenant : le suivant de l'avenant imprime, ou le premier.
    let suivant = match avenant {
        Some(n) => n.suivant(),
        None => NumeroDAvenant::premier(),
    };
    let refaire = match avenant {
        Some(_) => format!("Non : refaire {}, à partir {}", ce, match base {
            Some(n) => format!("de l'{}", avenant_dit(Some(n))),
            None => "du contrat".to_string(),
        }),
        None => "Non : refaire le contrat".to_string(),
    };
    // Le papier imprime qui attend, tel que la question le nomme : celui que « oui » note signe.
    let papier = PapierVise { salarie: vise.salarie.clone(), debut: vise.debut, numero: vise.numero.clone(), avenant };
    let oui = format!("Oui, il est signé : faire l'{}, à partir de {}", avenant_dit(Some(suivant)), ce);
    QuestionDuPapier {
        titre: format!("{} — {}", nom, ce),
        texte: format!("{} a été imprimé le {} pour le faire signer. Depuis, l'engagement a encore changé.", socle::texte::majuscule(&ce), le.jj_mm()),
        question: format!("{} imprimé a-t-il été signé ?", socle::texte::majuscule(&ce)),
        reponses: vec![
            crate::ecran::ReponseDuRang {
                fait: crate::ecran::CeQueFaitLaReponse::Agir(crate::etapes::action(Route::ContratRecu, ChargeRecu::un(mois, papier, true), None, oui.clone())),
                libelle: oui,
            },
            crate::ecran::ReponseDuRang { libelle: refaire, fait: crate::ecran::CeQueFaitLaReponse::Ajouter { part: PartDuContrat { non_signes: vec![vise], ..PartDuContrat::default() } } },
        ],
    }
}

/// LA PASTILLE D'UN CONTRAT, dans les mots de la compagnie : ce qui est a faire signer, ce qui attend sa signature, ce
/// qui est signe ; le pourquoi est dans la frise. `a_demander` : le papier imprime qui se refait (son avenant, son jour) ;
/// `echeances` : ses dates, au jour `aujourdhui` ; passees, il est en retard ; `suivant` : le numero de l'avenant a faire ; `sans_courriel` : a envoyer, la boite posee, sans courriel du salarie.
fn pastille_du_contrat(
    etat: &crate::etapes::Signature,
    papiers: Option<&engagement::etats::EtatDesPapiers>,
    a_demander: Option<(Option<NumeroDAvenant>, Jour)>,
    suivant: Option<NumeroDAvenant>,
    sans_courriel: bool,
    a_envoyer: bool,
    echeances: &crate::etapes::Echeances,
    aujourdhui: Jour,
) -> Option<Pastille> {
    use socle::ecran::EtatDEcran;
    use crate::etapes::EtatCase;
    let remise = EtatCase::au_jour(Some(&echeances.contrat), aujourdhui).a_l_ecran();
    let a_refaire = EtatCase::au_jour(echeances.du_papier_a_refaire(etat.contrat_a_refaire), aujourdhui).a_l_ecran();
    let (ton, mots) = if let Some(pourquoi) = &etat.inconnu {
        (EtatDEcran::Refuse, pourquoi.clone())
    } else if let Some((avenant, le)) = a_demander {
        (a_refaire, format!("{} imprimé le {} : signé ou pas ?", sans_article(avenant), le.jj_mm()))
    } else if etat.caduc && etat.contrat_a_refaire {
        (a_refaire, "contrat à refaire signer".to_string())
    } else if etat.caduc {
        match etat.attend.as_ref().and_then(|a| a.avenant) {
            Some(n) => (a_refaire, format!("{} à refaire signer", avenant_dit(Some(n)))),
            // Sans papier lu, l'avenant n'a pas encore son numero : la pastille ne l'invente pas.
            None => (a_refaire, match suivant {
                Some(n) => format!("{} à faire signer", avenant_dit(Some(n))),
                None => "avenant à faire signer".to_string(),
            }),
        }
    } else if let Some(a) = etat.attend.as_ref() {
        let remis = if a.par_courriel { "envoyé" } else { "imprimé" };
        (EtatDEcran::EnAttente, format!("{} {} le {}, pas encore signé", sans_article(a.avenant), remis, a.le.jour().jj_mm()))
    } else if let Some((avenant, le)) = papiers.and_then(|e| e.signe.as_ref()).and_then(|s| s.signe.map(|le| (s.avenant, le))) {
        (EtatDEcran::Fait, format!("{} signé le {}", sans_article(avenant), le.jour_de_paris().jj_mm()))
    } else if a_envoyer {
        (remise, "contrat à faire signer".to_string())
    } else {
        return None;
    };
    let mots = if sans_courriel { format!("{} · pas de courriel : à imprimer", mots) } else { mots };
    Some(Pastille::de(ton, &mots))
}

/// « contrat », « avenant n° 2 ».
fn sans_article(avenant: Option<NumeroDAvenant>) -> String {
    match avenant {
        Some(n) => avenant_dit(Some(n)),
        None => "contrat".to_string(),
    }
}

/// LE FICHIER D'UN PAPIER PARTI (`Papier::ligne`, le rang de sa ligne au journal des envois) du contrat `numero` de
/// `salarie` : le mois et le fichier ou il s'est range ; revenu signe, son exemplaire contresigne quand il s'est ecrit
/// (un papier note signe a la main n'en a pas : c'est le papier parti).
fn fichier_du_papier(lignes: &[journal::Ligne], p: &engagement::departs::Papier, salarie: &IdSalarie, numero: Option<&NumeroContrat>) -> Option<(Mois, NomDeFichier)> {
    let e = lignes.get(p.ligne)?.signature()?;
    let piece = match p.avenant {
        Some(a) => journal::PieceDuContrat::Avenant(a),
        None => journal::PieceDuContrat::Contrat,
    };
    let x = e.detail.contrats.iter().find(|x| x.salarie == *salarie && x.numero.as_ref() == numero && x.piece() == piece)?;
    let contresigne = p.signe.and_then(|_| e.retours.iter().rev().find(|d| d.salarie == *salarie && d.numero.as_ref() == numero && d.avenant == p.avenant && d.recu)).and_then(|d| d.fichier_signe.clone());
    // Signe, l'exemplaire contresigne quand il s'est ecrit ; sinon le papier parti.
    Some((x.mois, match contresigne {
        Some(f) => f,
        None => x.fichier.clone(),
    }))
}


/// Pourquoi rien ne part se faire signer, et ou poser ce qui manque : la signature de l'employeur.
const SANS_SIGNATURE: &str = concat!("Pour envoyer un contrat à signer, posez la signature de l'employeur dans ", droit::page!(Identite), ".");

/// LA SIGNATURE DE L'EMPLOYEUR EST POSEE : le fichier que porte chaque contrat et chaque avenant qui part
/// (`documents::contrat::description`, `documents::bulletin::identite_de`). Le logo est facultatif ; elle, non : sans elle,
/// rien ne part se faire signer (`demander_signature`), et `signature-apercu` et `avenant-apercu` n'en ouvrent pas le
/// geste. Imprime, un contrat se signe a la main. Un disque qui ne repond pas est une erreur, pas une signature absente.
pub(crate) fn signature_posee(ctx: &Contexte) -> R<bool> {
    Ok(documents::bulletin::identite_de(&ctx.gabarits(), documents::SorteDImage::Signature.nom())?.is_some())
}

/// L'encart qui dit pourquoi aucun envoi a la signature n'est ouvert.
fn encart_sans_signature() -> Encart {
    Encart::de(socle::ecran::EtatDEcran::AFaire, "Signature de l'employeur", SANS_SIGNATURE)
}

/// UN CONTRAT DU MOIS QUI SE FAIT SIGNER ICI (`signature-apercu`) : qui, quoi, ou en est sa signature (parti, revenu,
/// caduc, son avenant), et ce que la boite en fait (`a_envoyer`, `en_avenant`, `en_attente`) ; ce qu'elle en montre est
/// son rang (`RangDeLaSignature`).
///
/// Contrats du mois dans la boîte des contrats : `signature-apercu`) : chacun le papier que sa pastille nomme et le
/// geste qui l'ouvre, `papier-apercu` ou `piece-partie` ; ce qu'il ajoute, coché, à chaque bouton du bas, case par case
/// (contrats, avenants, renvois, papiers à noter signés ou pas signés) ; un bouton du bas, qui fait partir (imprimer,
/// envoyer / réenvoyer à la signature) ou qui note (signé, non signé ; `PartDuContrat` ; `GesteDesContrats` ;
/// `GesteDesRecus`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ContratASigner {
    pub(crate) salarie: droit::contexte::IdSalarie,
    pub(crate) nom: String,
    /// Le courriel du salarie, s'il est dit.
    pub(crate) destinataire: Option<droit::fiche::Courriel>,
    spectacle: String,
    pub(crate) contrat: PeriodeOuverte,
    pub(crate) numero: Option<NumeroContrat>,
    periode_dit: String,
    pub(crate) demande_le: Option<InstantOuJour>,
    pub(crate) par: Option<documents::ModeDeRemise>,
    /// Un courriel a deja demande de signer ce contrat (le journal le dit) : le redemander est un rappel.
    #[serde(skip)]
    pub(crate) demande_par_courriel: bool,
    /// L'avenant qui attend, un courriel l'a deja demande : le redemander est un rappel.
    #[serde(skip)]
    pub(crate) avenant_par_courriel: bool,
    /// A envoyer (jamais parti, ou un papier a refaire).
    #[serde(skip)]
    pub(crate) a_envoyer: bool,
    pub(crate) en_avenant: bool,
    /// Parti et pas revenu signe.
    #[serde(skip)]
    pub(crate) en_attente: bool,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    pub(crate) recu_le: Option<Moment>,
    pub(crate) caduc: bool,
    pub(crate) avenant: Option<AvenantParti>,
    pub(crate) avenant_attendu: bool,
    /// Le papier qui attend, parti par courriel, se refait : la boite se releve avant (`EtatDesPapiers::a_relever`).
    #[serde(skip)]
    pub(crate) a_relever: bool,
    /// Le papier qui attend, imprime, se refait : sa question, mot pour mot (`EtatDesPapiers::a_demander`) ; sans sa
    /// reponse (signe, il se note par `contrat-recu` ; pas signe, `ChargeSignature::non_signes`), aucun geste ne le
    /// refait (`ecarter`).
    #[serde(skip)]
    pub(crate) a_demander: Option<String>,
}

/// CE QUE REND `signature-apercu` : un ecran qui s'ouvre en boite (`catalogue::Ecran::Boite`), son titre et le mot qui la
/// referme ; ses encarts (la signature d'un clic, ou pourquoi rien ne part sans la signature de l'employeur ; une
/// compagnie fictive ; ce qui empeche de lire les contrats ; un avenant parti qui n'attend plus ; comment la liste se
/// lit ; rien a faire partir) ; un rang par contrat du mois qui se fait signer ici, sa pastille (ou en est son papier),
/// ses gestes (voir le papier tel qu'il partirait ; ouvrir celui qui est parti ; ses autres versions), et sa case, cochee
/// d'avance quand il est a envoyer, avec sa part dans les boutons du bas et la question d'un papier imprime qui se refait ;
/// puis les boutons du bas, chacun sur les contrats coches : noter signe, noter non signe, imprimer, et envoyer a la
/// signature quand la boite et la signature de l'employeur sont posees (alors le principal, par son rang).
#[derive(Debug, Serialize)]
pub(crate) struct ApercuSignature {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranDeLaBoite>,
    mois: Mois,
    /// TOUS LES CONTRATS DU MOIS qui se font signer ici : ce que les gestes et l'horloge en lisent.
    #[serde(skip)]
    pub(crate) contrats: Vec<ContratASigner>,
    phrases: Vec<String>,
    /// Le releve de la boite fait a l'ouverture de la route (`boite_ouverte`) : ce qu'il a trouve et ses incidents ; aucun
    /// sans boite liee, ni quand le moteur lit l'etat des contrats pour lui-meme (l'horloge, un geste).
    #[serde(skip_serializing_if = "Option::is_none")]
    releve: Option<envois::releve_signatures::ReleveDite>,
}

/// La note d'un papier : sa phrase, et quand il est revenu signe (rien quand la note est retiree).
#[derive(Debug, Serialize)]
pub(crate) struct NoteRecue {
    phrase: Phrase,
    salarie: droit::contexte::IdSalarie,
    debut: Jour,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    recu: Option<Moment>,
}

/// Ce que rend `contrat-recu` : la phrase, et la note de chaque papier.
#[derive(Debug, Serialize)]
pub(crate) struct NotesRecues {
    phrase: Phrase,
    notes: Vec<NoteRecue>,
}

/// `contrat-recu` : chaque papier de `recus` noté revenu signe, puis la note de chaque papier de `retires` retiree.
/// Toutes se preparent avant qu'une s'ecrive : un papier refuse, rien n'est ecrit. Aucun papier : rien a noter.
fn contrats_recus(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeRecu, qui: &str) -> R<NotesRecues> {
    let mut preparees = Vec::new();
    for (papiers, recu) in [(&c.recus, true), (&c.retires, false)] {
        for p in papiers.iter().flatten() {
            preparees.push(note_preparee(ctx, compagnie, c.mois, p, recu, qui, None)?);
        }
    }
    let notes = preparees.into_iter().map(|n| ecrire_la_note(ctx, n)).collect::<R<Vec<_>>>()?;
    let phrase = match notes.is_empty() {
        true => socle::phrase!("Rien à noter : aucun contrat coché n'attend de signature."),
        false => Phrase::jointes(notes.iter().map(|n| n.phrase.clone()), " "),
    };
    Ok(NotesRecues { phrase, notes })
}

/// Ce que rend `contrats-imprimer` : sa phrase, le PDF a imprimer tel que sa boite le propose (`fichier_ecrit`, comme les
/// documents du mois et l'etat des virements), et ce que l'impression a ecrit.
#[derive(Debug, Serialize)]
pub(crate) struct Imprimes {
    phrase: Phrase,
    fichier_ecrit: socle::ecran::FichierEcrit,
    #[serde(flatten)]
    impression: Impression,
}

/// Ce que rend `demander-signature` : sa phrase, le titre de ce qui est parti (des contrats, des avenants, ou les deux),
/// les adresses servies, les contrats et les avenants partis, ce qui n'est pas parti (pas de courriel), et, dans une
/// compagnie fictive, les signatures revenues aussitot.
#[derive(Debug, Serialize)]
pub(crate) struct SignaturesDemandees {
    phrase: Phrase,
    titre: &'static str,
    partis: Vec<droit::fiche::Courriel>,
    contrats: Vec<ContratParti>,
    avertissements: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signatures: Option<ReleveDite>,
}

/// Un avenant deja parti, et ce que la boite en dit.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct AvenantDit {
    #[serde(flatten)]
    parti: AvenantParti,
    phrase: Phrase,
}

/// Ce que rend `avenant-apercu` : un ecran qui s'ouvre en boite, « Avenant au contrat … » : ses encarts (ce que l'avenant
/// change, celui qu'il remplace, la signature de l'employeur qui manque) ; un rang pour le contrat (son salarie, son
/// spectacle, sa periode, ou il en est, les avenants deja partis ; le dossier d'un contrat signe hors du logiciel ; ce
/// qui est parti, `pieces-parties`), puis un rang par modification (l'article, l'ancien texte et le nouveau, ou ce qui
/// change dit en clair) ; sa case, la date d'effet de l'avenant (`avenants`), et ses gestes, qui la prennent : voir
/// l'avenant tel qu'il partirait (`papier-apercu`), l'envoyer (`demander-signature`). Parti, la boite se ferme.
#[derive(Debug, Serialize)]
pub(crate) struct ApercuAvenant {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranDeLAvenant>,
}

/// L'ecran de la boite d'un avenant : ses gestes voient le papier ou l'envoient, et prennent sa case (la date d'effet).
type EcranDeLAvenant = crate::ecran::EcranRendu<ChargeDeLaBoite, &'static str>;
type RangDeLAvenant = crate::ecran::RangDeLEcran<ChargeDeLaBoite, crate::SansCharge, crate::SansCharge>;

/// UN ENVOI QUE L'APERCU D'UN AVENANT OUVRE (`demander-signature`) : l'avenant, sa case `avenants` saisie dans la boite
/// (`ApercuAvenant::cases`) ; ou le contrat refait, sans case.
pub(crate) type GesteDeLAvenant = crate::imprevus::GesteDeRoute<ChargeSignature, crate::SansCharge, crate::SansCharge>;

const ENVOYER_L_AVENANT: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Envoyer l'avenant");
const L_AVENANT: crate::catalogue::Affiche = crate::catalogue::Affiche::new("L'avenant");

/// Une piece partie pour un contrat : ce qu'elle est, quand ; le geste qui l'ouvre (`piece-partie`) quand son fichier
/// est la, et sinon la phrase qui le dit (`absente`). Elle se montre en rang de la boite (`en_rang`).
struct PiecePartie {
    quoi: String,
    quand: InstantOuJour,
    quand_dit: String,
    /// Ce qu'elle a declare pour le salarie, relu du fichier parti (une DPAE : `dpae_en_clair`) ; rien pour une autre.
    declare: Vec<String>,
    ouvrir: Option<crate::etapes::Action>,
    absente: Option<&'static str>,
}

impl PiecePartie {
    /// Son rang dans la boite : ce qu'elle est, quand, ce qu'elle a declare pour le salarie, la phrase d'un fichier qui
    /// n'y est plus, et le geste qui l'ouvre (la piece telle qu'elle est partie).
    fn en_rang(self) -> RangDeLaBoite {
        let dit = std::iter::once(self.quand_dit).chain(self.declare).chain(self.absente.map(String::from)).collect();
        crate::ecran::RangDeLEcran { actions: self.ouvrir.into_iter().collect(), ..crate::ecran::RangDeLEcran::dit(self.quoi, dit) }
    }
}

type RangDeLaBoite = crate::ecran::RangDeLEcran<crate::SansCharge, crate::SansCharge, crate::SansCharge>;

/// CE QUE REND `pieces-parties` : la boite d'un carre, un ecran qui s'ouvre en boite (`ecran::EcranEnBoite`). Sa phrase
/// (chaque piece partie et son jour) ; son titre ; l'encart d'un contrat qui n'est plus le bon ; le rang du carre, quand le
/// mois montre l'engagement (`etapes::BoiteDUnCarre` : ce qu'il est, son etat, la phrase d'une boite sans piece, le dossier
/// d'un contrat signe ailleurs, ses gestes), ou ce qui manque pour calculer son etat (regarder les pieces n'est jamais
/// refuse) ; un rang par piece partie pour cet acte ; le mot qui la referme.
#[derive(Debug, Serialize)]
struct PiecesParties {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<crate::ecran::EcranRendu<crate::SansCharge>>,
}

// ------------------------------------------------------------------ versions-du-contrat et revenir-a-la-version

charge! {
    /// La charge de `versions-du-contrat` : le mois de la boite, et le contrat (son salarie, son premier jour, son numero).
    ///
    /// Les versions d'un contrat : `versions-du-contrat`) : celles où un terme change, chacune avec les papiers partis
    /// sur elle et leurs gestes ; et la carte qui reprend une version (`revenir-a-la-version` ; `VersionsDuContrat` ;
    /// `VersionDuContrat` ; `PapierDeLaVersion` ; `ChargeRevenir` ; `Revenue`.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeVersions {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) salarie: IdSalarie = dit("Salarié", "la clé du salarié"),
        pub(crate) debut: Jour = dit("Début", "le premier jour du contrat"),
        pub(crate) numero: NumeroContrat = dit("Contrat", "le numéro du contrat"),
    }
}

charge! {
    /// La charge de `revenir-a-la-version` : le mois de la carte, le contrat, et la version qu'elle reprend.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeRevenir {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) salarie: IdSalarie = dit("Salarié", "la clé du salarié"),
        pub(crate) debut: Jour = dit("Début", "le premier jour du contrat"),
        pub(crate) numero: NumeroContrat = dit("Contrat", "le numéro du contrat"),
        pub(crate) version: engagement::stock::VersionDeLEngagement = dit("Version", "le numéro de la version que la carte reprend"),
    }
}

/// Ce que rend `versions-du-contrat` : sa phrase, son titre, le geste qui revient a la boite, et ses versions, de la
/// plus ancienne a la presente.
#[derive(Debug, Serialize)]
pub(crate) struct VersionsDuContrat {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<crate::ecran::EcranRendu<crate::SansCharge>>,
}

/// Un rang de la frise des versions : une version, ou un papier parti sur elle.
type RangDesVersions = crate::ecran::RangDeLEcran<crate::SansCharge, crate::SansCharge, crate::SansCharge>;

/// UNE VERSION DU CONTRAT, telle que la frise la montre : son titre (« Version 1 — le 14/11 »), ce qui a change depuis
/// la precedente, les papiers partis sur elle, et le geste qui y fait revenir la carte (aucun sur celle qui vaut).
#[derive(Debug)]
pub(crate) struct VersionDuContrat {
    titre: String,
    /// Le jour de sa validation (« le 14/11 »).
    jour: String,
    changements: Vec<String>,
    papiers: Vec<PapierDeLaVersion>,
    /// Ce qui est parti d'autre sur elle (la DPAE, les documents, une DSN, un signalement : `versions::partis_sur_la_version`),
    /// et sur les versions qui ne se montrent pas apres elle.
    partis: Vec<String>,
    revenir: Option<crate::etapes::Action>,
    /// Sur celle qui vaut, au lieu de « revenir » : « C'est la version d'aujourd'hui. »
    aujourd_hui: Option<&'static str>,
}

impl VersionDuContrat {
    /// SES RANGS, dans la frise : la version (son titre ; son jour, ce qui a change, ou qu'elle vaut aujourd'hui ; le
    /// geste qui y fait revenir la carte, ce qui est parti d'autre sur elle), puis chaque papier parti sur elle (sa
    /// pastille, ses gestes).
    fn en_rangs(self) -> impl Iterator<Item = RangDesVersions> {
        let partis = (!self.partis.is_empty()).then(|| format!("Parti : {}", self.partis.join(" ; ")));
        let dit = std::iter::once(self.jour).chain(self.changements).chain(partis).chain(self.aujourd_hui.map(String::from)).collect();
        let version = RangDesVersions { actions: self.revenir.into_iter().collect(), ..RangDesVersions::dit(self.titre, dit) };
        std::iter::once(version).chain(self.papiers.into_iter().map(|p| RangDesVersions { pastille: Some(p.pastille), actions: p.gestes, ..RangDesVersions::dit(String::new(), Vec::new()) }))
    }
}

/// UN PAPIER PARTI SUR UNE VERSION : sa pastille (ce qu'il est, quand il est parti, s'il est signe), et ses gestes :
/// le reimprimer, le noter signe ou pas signe.
#[derive(Debug)]
pub(crate) struct PapierDeLaVersion {
    pastille: Pastille,
    gestes: Vec<crate::etapes::Action>,
}

/// L'engagement valide du contrat vise, ou le refus qui le dit.
fn valide_du_vise(ctx: &Contexte, salarie: &IdSalarie, numero: &NumeroContrat) -> R<engagement::etats::Valide> {
    engagement::etats::valide_du_contrat(ctx, salarie, numero)?
        .ok_or_else(|| refus(format!("Aucun engagement validé de {} sous le contrat {}. Rien n'est écrit.", ctx.nomme(salarie), numero)))
}

/// `versions-du-contrat` : les versions du contrat vise, chacune avec ce qui a change et les papiers partis sur elle.
/// Une version ou aucun terme ne change (la meme, revalidee) ne se montre pas : ses papiers vont a celle qui la precede.
/// Lu au journal ; rien n'est ecrit.
fn versions_du_contrat(ctx: &Contexte, c: ChargeVersions) -> R<VersionsDuContrat> {
    use socle::ecran::EtatDEcran;
    let v = valide_du_vise(ctx, &c.salarie, &c.numero)?;
    let present = v.objet().brut.valide.as_ref();
    // Toutes les versions, de la plus ancienne a la presente : (son numero, quand elle a ete validee, sa saisie).
    let toutes: Vec<(Option<engagement::stock::VersionDeLEngagement>, Moment, Option<&engagement::stock::Saisie>)> = v
        .versions()
        .iter()
        .map(|x| (Some(x.version), x.valide_le, x.saisie.as_ref()))
        .chain(present.map(|p| (p.version, v.le(), p.saisie.as_ref())))
        .collect();
    // Celles qui se montrent : la premiere, puis chacune ou un terme change ; (son rang dans `toutes`, ses changements).
    let mut montrees: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, (_, _, saisie)) in toutes.iter().enumerate() {
        let changements = match i {
            0 => Vec::new(),
            _ => engagement::versions::changements(ctx, toutes[i - 1].2, *saisie)?,
        };
        if i == 0 || !changements.is_empty() {
            montrees.push((i, changements));
        }
    }
    // Le papier va a la version montree qui vaut quand il part : celle de son numero, ou la derniere montree avant elle.
    // Une ancienne ligne qui ne dit pas sa version : celle qui valait quand il est parti. Un papier part d'un engagement
    // valide : il a toujours une version avant lui, et la premiere est toujours montree.
    let journal = envois::journal::lu(&ctx.racine)?;
    let rang_de = |p: &engagement::departs::Papier| -> Option<usize> {
        let i = match p.version {
            Some(n) => toutes.iter().position(|(x, _, _)| *x == Some(n)),
            None => toutes.iter().rposition(|(_, le, _)| socle::paris::InstantOuJour::from(*le) <= p.le),
        }?;
        montrees.iter().rposition(|(m, _)| *m <= i)
    };
    let derniere = montrees.len().saturating_sub(1);
    let mut versions: Vec<VersionDuContrat> = montrees
        .iter()
        .enumerate()
        .map(|(k, (i, changements))| {
            let (n, le, _) = toutes[*i];
            let titre = match n {
                Some(n) => format!("Version {}", n),
                None => "Version".to_string(),
            };
            let jour = format!("le {}", le.jour_de_paris().jj_mm());
            let aujourd_hui = (k == derniere).then_some("C'est la version d'aujourd'hui.");
            let revenir = n.filter(|_| k != derniere).map(|version| {
                crate::etapes::action(
                    Route::RevenirALaVersion,
                    ChargeRevenir { mois: c.mois, salarie: c.salarie.clone(), debut: c.debut, numero: c.numero.clone(), version },
                    None,
                    "Revenir à cette version".into(),
                )
            });
            VersionDuContrat { titre, jour, changements: changements.clone(), papiers: Vec::new(), partis: Vec::new(), revenir, aujourd_hui }
        })
        .collect();
    // Ce qui est parti d'autre sur chaque version va a la version montree qui vaut alors, comme ses papiers.
    for (i, (n, _, _)) in toutes.iter().enumerate() {
        if let Some(x) = montrees.iter().rposition(|(m, _)| *m <= i).and_then(|k| versions.get_mut(k)) {
            x.partis.extend(engagement::versions::partis_sur_la_version(&v, &journal.departs, *n));
        }
    }
    let papiers = journal.departs.papiers(&c.salarie, &c.numero);
    for (i, p) in papiers.iter().enumerate() {
        // Un papier refait par un autre du meme nom (l'avenant n° 1 imprime, puis refait et envoye) ne se note plus :
        // la note va au dernier parti de sa piece (`contrat_recu`).
        let refait = papiers[i + 1..].iter().any(|x| x.avenant == p.avenant);
        let quoi = socle::texte::majuscule(&sans_article(p.avenant));
        let remis = if p.par_courriel { "envoyé" } else { "imprimé" };
        let (ton, etat) = match p.signe {
            Some(le) => (EtatDEcran::Fait, format!("signé le {}", le.jour_de_paris().jj_mm())),
            None if refait => (EtatDEcran::Information, "refait depuis".to_string()),
            None => (EtatDEcran::EnAttente, "pas signé".to_string()),
        };
        let pastille = Pastille::de(ton, &format!("{} {} le {} : {}", quoi, remis, p.le.jour().jj_mm(), etat));
        let mut gestes = Vec::new();
        if let Some((mois, fichier)) = fichier_du_papier(&journal.lignes, p, &c.salarie, Some(&c.numero)) {
            gestes.push(crate::etapes::action(Route::PiecePartie, crate::documents::ChargePiecePartie { mois, fichier }, None, "Réimprimer".into()));
        }
        if !refait {
            let vise = PapierVise { salarie: c.salarie.clone(), debut: c.debut, numero: Some(c.numero.clone()), avenant: p.avenant };
            let (libelle, recu) = match p.signe {
                Some(_) => (NOTER_NON_SIGNE, false),
                None => (NOTER_SIGNE, true),
            };
            gestes.push(crate::etapes::action(Route::ContratRecu, ChargeRecu::un(c.mois, vise, recu), None, libelle.texte().to_string()));
        }
        if let Some(x) = rang_de(p).and_then(|k| versions.get_mut(k)) {
            x.papiers.push(PapierDeLaVersion { pastille, gestes });
        }
    }
    let nom = ctx.nomme(&c.salarie);
    let phrase = socle::phrase!(
        "{}, contrat {} : {}.",
        nom,
        c.numero,
        versions.iter().map(|x| format!("{} ({} papier{})", x.titre, x.papiers.len(), if x.papiers.len() > 1 { "s" } else { "" })).collect::<Vec<_>>().join(" ; ")
    );
    // Ouverte depuis la boite des contrats, elle s'ouvre par-dessus : la refermer y revient.
    let ecran = crate::ecran::EcranRendu { rangs: versions.into_iter().flat_map(VersionDuContrat::en_rangs).collect(), ..crate::ecran::EcranRendu::vide() };
    Ok(VersionsDuContrat { phrase, boite: crate::ecran::EcranEnBoite { titre: format!("Versions — {}, contrat {}", nom, c.numero), fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran } })
}

/// Ce que rend `revenir-a-la-version` : sa phrase.
#[derive(Debug, Serialize)]
pub(crate) struct Revenue {
    phrase: Phrase,
}

/// `revenir-a-la-version` : la carte du contrat, au mois dit, reprend ce que disait la version demandee, en brouillon
/// (`stock::Ecrit::brouillon`) ; l'engagement reste tel qu'il est valide tant que « Modifier l'engagement » ne l'a pas
/// enregistre, avec ce que ce geste avertit. Refus : un contrat sans engagement valide, une version qu'il n'a pas ou qui
/// ne garde pas sa saisie, un mois ou elle n'a pas de carte ; rien n'est ecrit.
fn revenir_a_la_version(ctx: &Contexte, c: ChargeRevenir) -> R<Revenue> {
    crate::mois::avant_d_ecrire(ctx, c.mois)?;
    let v = valide_du_vise(ctx, &c.salarie, &c.numero)?;
    let nom = ctx.nomme(&c.salarie);
    let version = v.version_numero(c.version).ok_or_else(|| refus(format!("Le contrat {} de {} n'a pas de version {}. Rien n'est écrit.", c.numero, nom, c.version)))?;
    let saisie = version.saisie().ok_or_else(|| refus(format!("La version {} du contrat {} ne garde pas ce qu'elle disait : elle ne se reprend pas. Rien n'est écrit.", c.version, c.numero)))?;
    let carte = v
        .objet()
        .d_apres_la_saisie(saisie)
        .vue(c.mois, &ctx.lu.catalogues)?
        .ok_or_else(|| refus(format!("La version {} du contrat {} n'a pas de carte en {}. Rien n'est écrit.", c.version, c.numero, c.mois.libelle(socle::mois::Graphie::Accentuee))))?;
    let mut o = v.objet().clone();
    o.brut_mut().brouillon = Some(engagement::stock::CarteEnBrouillon { mois: c.mois, carte, pas_verse: false });
    engagement::stock::ecrire_a_sa_place(ctx, &mut o)?;
    Ok(Revenue {
        phrase: socle::phrase!("La carte de {} en {} reprend la version {} : la relire, puis « Modifier l'engagement ».", nom, c.mois.libelle(socle::mois::Graphie::Accentuee), c.version),
    })
}

// ------------------------------------------------------------------ l'aiguillage

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    let compagnie = || variables_de_la_compagnie(&ctx.lu);
    match porte.route {
        Route::SignatureApercu => {
            let c = charge.lire::<ChargeApercuSignature>()?;
            en_json(boite_ouverte(ctx, &compagnie(), c.mois, c.salaries.as_deref())?)
        }
        Route::AvenantApercu => en_json(avenant_apercu(ctx, &compagnie(), &charge.lire()?)?),
        Route::PapierApercu => en_json(papier_apercu(ctx, &compagnie(), charge.lire()?)?),
        Route::PiecesParties => en_json(pieces_parties(ctx, charge.lire()?)?),
        Route::DemanderSignature => en_json(demander_signature(ctx, &compagnie(), charge.lire()?, charge.mot_de_passe().cloned(), &mut || client_courriel(ctx))?),
        Route::ContratsImprimer => en_json(contrats_imprimer(ctx, &compagnie(), charge.lire::<ChargeImprimer>()?.signature(), INTERFACE)?),
        Route::ContratRecu => en_json(contrats_recus(ctx, &compagnie(), &charge.lire()?, INTERFACE)?),
        Route::VersionsDuContrat => en_json(versions_du_contrat(ctx, charge.lire()?)?),
        Route::RevenirALaVersion => en_json(revenir_a_la_version(ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------ contrat-recu

/// LA REPONSE « JE SIGNE » QUE LA RELEVE A TROUVEE (`gestes::releve_signatures`) : son code, l'adresse d'ou elle vient,
/// sa date, l'identifiant du message, la preuve archivee, l'exemplaire contresigne, la mention posee, ce qu'elle signe
/// (un contrat ou un avenant, et son numero).
pub(crate) struct ParCourriel {
    pub(crate) code: documents::fiche_questionnaire::CodeDeDemande,
    pub(crate) adresse: droit::fiche::Courriel,
    pub(crate) quand: Moment,
    pub(crate) message: String,
    pub(crate) preuve: String,
    /// L'exemplaire contresigne ; aucun quand rien ne s'est contresigne.
    pub(crate) fichier_signe: Option<NomDeFichier>,
    /// La mention posee ; aucune quand la fiche ne dit pas le nom du salarie (rien ne s'est contresigne).
    pub(crate) mention: Option<String>,
    /// L'acte de la demande (`avenant`, `remplace`) ; aucun pour le contrat lui-meme (la forme du journal des envois,
    /// `envois::etats`).
    pub(crate) acte: Option<envois::journal::ActeDuContrat>,
    pub(crate) avenant: Option<NumeroDAvenant>,
}

/// UN CONTRAT (OU UN AVENANT) REVENU SIGNE, ou la note retiree (`recu` faux). Une ligne de journal, pas un etat de la saisie :
/// elle date un fait du monde, sur la ligne de l'envoi. Rien ne part, aucun compteur ne bouge. `qui` : l'ecran, l'horloge
/// d'une compagnie fictive, la releve. `courriel` : la reponse « Je signe » que la releve a trouvee ; la note est alors
/// datee de la SIGNATURE, pas du releve, et porte ce qui la prouve.
pub(crate) fn contrat_recu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, c: &PapierVise, recu: bool, qui: &str, courriel: Option<&ParCourriel>) -> R<NoteRecue> {
    let note = note_preparee(ctx, compagnie, mois, c, recu, qui, courriel)?;
    ecrire_la_note(ctx, note)
}

/// UNE NOTE PRETE A S'ECRIRE : tout ce qui peut la refuser est deja lu (`note_preparee`) ; l'ecrire (`ecrire_la_note`)
/// ne refuse plus. Un geste qui note plusieurs papiers les prepare tous avant d'en ecrire un.
struct NotePreparee {
    salarie: IdSalarie,
    debut: Jour,
    numero: Option<NumeroContrat>,
    avenant: Option<NumeroDAvenant>,
    recu: bool,
    /// Le meme dernier mot, deja note a la main sur la ligne du dernier envoi : rien ne s'ecrit, la note dit quand.
    deja: Option<Moment>,
    retour: journal::RetourContrat,
    /// « Contrat CO5.26.01 de … », et ce qui attend encore apres la note (« ; l'avenant n° 1 attend sa signature »).
    papier: String,
    reste: String,
}

/// LE PAPIER QUE PORTE UNE LIGNE DU JOURNAL : parti sur cette ligne, du salarie, sous ce numero, contrat ou avenant.
fn porte_le_papier(l: &journal::Ligne, salarie: &IdSalarie, numero: Option<&NumeroContrat>, avenant: Option<NumeroDAvenant>) -> bool {
    l.signature().is_some_and(|e| {
        e.detail.contrats.iter().any(|x| {
            etats::papier_parti(e, x)
                && x.salarie == *salarie
                && x.numero.as_ref() == numero
                && match avenant {
                    Some(a) => x.piece() == journal::PieceDuContrat::Avenant(a),
                    None => x.piece() == journal::PieceDuContrat::Contrat,
                }
        })
    })
}

/// LA NOTE D'UN PAPIER, lue sans rien ecrire, ou son refus (`contrat_recu`).
fn note_preparee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, c: &PapierVise, recu: bool, qui: &str, courriel: Option<&ParCourriel>) -> R<NotePreparee> {
    let (salarie, debut) = (&c.salarie, c.debut.iso());
    // LE CONTRAT, pas le salarie : son numero, celui que l'ecran affiche (ou que la releve a lu) ; sans numero, l'engagement
    // de ce salarie qui commence ce jour-la.
    let numero = c.numero.as_ref();
    let aucun = || {
        refus(format!(
            "Aucun engagement de {} commençant le {}{} dans la saisie enregistrée de {}.",
            salarie,
            debut,
            numero.map(|n| format!(" (n° {})", n)).into_iter().collect::<String>(),
            mois
        ))
    };
    // Le mois de sa paie : un contrat numerote retrouve son engagement valide par son numero, ou qu'il soit ecrit
    // maintenant (l'avenant d'un contrat passe a un autre mois revient au mois du contrat parti) ; sans numero, le mois dit.
    let mois_paie = match numero {
        Some(n) => engagement::etats::valide_du_contrat(ctx, salarie, n)?.ok_or_else(aucun)?.mois_de_sa_paie(mois, &ctx.lu.catalogues)?,
        None => mois,
    };
    // Les paies telles que la DSN les a declarees, sans rien ecrire.
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let paies = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois_paie, None, &departs)?.1;
    let trouvee = paies.iter().position(|p| {
        p.salarie.id == *salarie
            && match numero {
                Some(n) => p.engagement.numero.as_ref() == Some(n),
                None => p.engagement.contrat().debut() == c.debut,
            }
    });
    let Some(rang) = trouvee else {
        return Err(aucun());
    };
    let p = &paies[rang];
    let numero_note = p.engagement.numero.clone();
    // CE QUI ATTEND ENCORE, lu avant d'ecrire (rien de ce qui peut refuser ne se lit apres) : le papier qui attend,
    // quand ce n'est pas celui qu'on note (la seule decision, `EtatDesPapiers::attend`).
    let attend_avant = match numero_note.as_ref() {
        Some(n) => match engagement::etats::valide_du_contrat(ctx, salarie, n)? {
            Some(v) => engagement::etats::etat_des_papiers(ctx, compagnie, &v, &departs)?.attend,
            None => None,
        },
        None => None,
    };
    let nom = crate::nom_a_l_ecran(&p.salarie, salarie);
    let avenant = c.avenant;
    let ce = match avenant {
        Some(a) => format!("avenant n° {}", a),
        None => "contrat".to_string(),
    };
    let (reponse, quand) = match courriel {
        Some(m) => (format!("contrat signé par courriel ({}, {})", m.code, m.adresse), m.quand),
        None => (
            if recu { format!("{} signé reçu, rangé à la main", ce) } else { format!("mention retirée : le {} signé n'est pas là", ce) },
            socle::temps::secondes().a_la_seconde(),
        ),
    };
    // CE QUI REVIENT SE RANGE SUR LA LIGNE DE L'ENVOI : la derniere qui a fait partir ce contrat (ou cet avenant).
    let av = courriel.and_then(|m| m.avenant).or(avenant);
    let retour = journal::RetourContrat {
        salarie: c.salarie.clone(),
        contrat: p.engagement.contrat(),
        recu,
        numero: numero_note.clone(),
        nom: nom.clone(),
        avenant: av,
        origine: courriel.map(|_| journal::OrigineDuRetourDeContrat::Courriel),
        code: courriel.map(|m| m.code.clone()),
        adresse: courriel.map(|m| m.adresse.clone()),
        quand,
        message: courriel.map(|m| m.message.clone()),
        preuve: courriel.map(|m| m.preuve.clone()),
        fichier_signe: courriel.and_then(|m| m.fichier_signe.clone()),
        mention: courriel.and_then(|m| m.mention.clone()),
        acte: courriel.and_then(|m| m.acte),
        qui: qui.to_string(),
        reponse,
    };
    // LA LIGNE DE SON DERNIER ENVOI : sans elle, le papier n'est jamais parti, rien ne peut en revenir.
    let lignes = journal::lu(&ctx.racine)?.lignes;
    let Some(derniere) = lignes.iter().rev().find(|l| porte_le_papier(l, salarie, numero_note.as_ref(), av)) else {
        return Err(refus(format!("Le {} de {} n'est jamais parti : rien ne peut en revenir. Rien n'est écrit.", ce, nom)));
    };
    // UNE NOTE A LA MAIN QUI REDIT LE DERNIER MOT DE LA PIECE, sur la ligne de son dernier envoi, n'ecrit rien : noter
    // deux fois « reçu signé » ne fait pas deux retours. Une reponse par courriel s'ecrit toujours : elle porte sa preuve.
    let deja = match courriel {
        Some(_) => None,
        None => etats::revenus(derniere).iter().rev().find(|d| d.salarie == *salarie && d.numero == numero_note && d.avenant == av).filter(|d| d.recu == recu).map(|d| d.quand),
    };
    // LE PAPIER NOTE, et ce qui attend encore : « Contrat CO5.26.01 de … noté reçu signé ; l'avenant n° 1 attend sa
    // signature. »
    let papier = match (av, numero_note.as_ref()) {
        (Some(a), Some(n)) => format!("Avenant n° {} au contrat {} de {}", a, n, nom),
        (Some(a), None) => format!("Avenant n° {} de {}", a, nom),
        (None, Some(n)) => format!("Contrat {} de {}", n, nom),
        (None, None) => format!("Contrat de {}", nom),
    };
    let reste: String = attend_avant.filter(|a| recu && a.avenant != av).map(|a| format!(" ; {}", attend_dit(a.avenant))).into_iter().collect();
    Ok(NotePreparee { salarie: c.salarie.clone(), debut: c.debut, numero: numero_note, avenant: av, recu, deja, retour, papier, reste })
}

/// LA NOTE PREPAREE S'ECRIT sur la ligne du dernier envoi de son papier, sauf si elle redit le dernier mot (`deja`).
fn ecrire_la_note(ctx: &Contexte, n: NotePreparee) -> R<NoteRecue> {
    let recu = n.recu;
    let (quand_note, fait) = match n.deja {
        Some(le) => (le, if recu { "déjà noté reçu signé" } else { "déjà en attente" }),
        None => {
            let quand_note = n.retour.quand;
            let (salarie, numero, avenant) = (n.salarie.clone(), n.numero.clone(), n.avenant);
            // La ligne s'est trouvee a la preparation, et une marche ecrit seule : elle est encore la.
            if journal::rattacher(&ctx.racine, |l| porte_le_papier(l, &salarie, numero.as_ref(), avenant), journal::Revenu::Contrat(n.retour))?.is_none() {
                return Err(refus(format!("{} : la ligne de son envoi n'est plus au journal.", n.papier)));
            }
            (quand_note, if recu { "noté reçu signé" } else { "de nouveau en attente" })
        }
    };
    let phrase = socle::phrase!("{} {}{}.", n.papier, fait, n.reste);
    Ok(NoteRecue { phrase, salarie: n.salarie, debut: n.debut, recu: recu.then_some(quand_note) })
}

// ------------------------------------------------------------------ contrats-imprimer et demander-signature

/// UN CONTRAT SIGNE PUIS CHANGE NE REPART PAS EN CONTRAT : il se modifie par un avenant (`signature-apercu` le dit,
/// `en_avenant`). Refus quand un contrat vise expressement (`contrats`, `salaries`) en est un -- il a pu revenir signe a
/// l'instant (`boite_ouverte`, `releve_avant_de_refaire`) ; rien n'est ecrit. Un contrat parti pas signe et change, lui, se refait.
/// `etats` : l'etat des contrats du mois que le geste a lu (`signature_apercu`).
fn refuser_les_contrats_partis(etats: &[ContratASigner], choisis: &Choisis) -> R<()> {
    if choisis.contrats.is_none() && choisis.salaries.is_none() {
        return Ok(());
    }
    for c in etats.iter().filter(|c| c.en_avenant) {
        let (salarie, debut, numero) = (&c.salarie, c.contrat.debut().iso(), c.numero.as_ref());
        let vise = choisis.salaries.as_ref().is_some_and(|l| l.iter().any(|x| *x == *salarie))
            || choisis.contrats.as_ref().is_some_and(|l| l.iter().any(|(s, d, n)| s == salarie && *d == debut && n.as_ref().is_none_or(|n| Some(n) == numero)));
        if vise {
            return Err(refus(format!(
                "Le contrat de {} est signé et l'engagement a changé depuis : il se modifie par un avenant, que la boîte « Faire signer les contrats » propose. Rien n'est parti.",
                c.nom
            )));
        }
    }
    Ok(())
}

/// UN PAPIER DE LA CHARGE QUI SE RELEVE AVANT DE PARTIR : celui qui attend, parti par courriel, et que la decision dit de
/// refaire (`EtatDesPapiers::a_relever`) ; sa reponse « Je signe » est peut-etre dans la boite. Seuls comptent les papiers
/// que la charge fait partir (`ChargeSignature::vise`).
fn se_releve_avant(c: &ChargeSignature, x: &ContratASigner) -> bool {
    x.a_relever && c.vise(x)
}

/// AVANT DE REFAIRE UN PAPIER PARTI PAR COURRIEL QUI ATTEND SA SIGNATURE, `demander-signature` releve la boite, le mot de
/// passe verifie (`releve_signatures::relever_signatures`) : la reponse a pu arriver depuis l'ouverture de la boite, et un
/// papier signe se modifie par un avenant, il ne se refait pas. Rend l'etat des contrats du mois, lu apres le releve, et,
/// si la boite n'a pas pu se lire (la boite, le transport : `ReleveSignatures::incidents`), pourquoi : les papiers qui en
/// avaient besoin, et eux seuls, ne partent pas (`ecarter`). Aucune signature arrivee : rien n'a change, l'etat lu
/// avant le releve reste celui du mois.
fn releve_avant_de_refaire(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeSignature, avant: Vec<ContratASigner>) -> R<(Vec<ContratASigner>, Option<String>)> {
    let releve = crate::gestes::releve_signatures::relever_signatures(ctx, None, None, INTERFACE)?;
    let contrats = if releve.recues.is_empty() { avant } else { signature_apercu(ctx, compagnie, c.mois, None)?.contrats };
    let rate = (!releve.incidents.is_empty()).then(|| releve.incidents.join(" ").trim_end_matches('.').to_string());
    Ok((contrats, rate))
}

/// LES PAPIERS DE LA CHARGE QUI NE SE REFONT PAS ENCORE, et pourquoi, chacun en sa phrase : un papier imprime qui attend
/// et pose sa question (`QuestionDuPapier`), sans la reponse « Non » (`non_signes`) ; un papier parti par courriel qui
/// attend, quand la boite n'a pas pu se relever (`rate`). Ils sortent de la charge, et rend ce qui reste a faire partir, les
/// papiers ecartes (qu'aucun choix ne reprend, `Choisis::ecartes`) et leurs phrases ; les autres papiers partent. Plus
/// rien a faire partir : refus, qui les nomme, et rien n'est ecrit.
fn ecarter(c: ChargeSignature, etats: &[ContratASigner], rate: Option<&str>) -> R<(ChargeSignature, Vec<ContratVise>, Vec<String>)> {
    let mut ecartes: Vec<ContratVise> = Vec::new();
    let mut phrases: Vec<String> = Vec::new();
    for x in etats.iter().filter(|x| x.a_envoyer && c.vise(x)) {
        let pourquoi = match (&x.a_demander, rate) {
            (Some(question), _) if !c.non_signe(x) => Some(format!("{} ({}) : {}", x.nom, contrat_dit(x.numero.as_ref()), question)),
            (_, Some(rate)) if x.a_relever => Some(format!(
                "{} ({}) : la boîte courriel n'a pas pu être relevée ({}) ; le papier qui attend sa signature ne se refait pas sans savoir s'il est revenu signé.",
                x.nom,
                contrat_dit(x.numero.as_ref()),
                rate
            )),
            _ => None,
        };
        if let Some(p) = pourquoi {
            ecartes.push(ContratVise { salarie: x.salarie.clone(), debut: x.contrat.debut(), numero: x.numero.clone() });
            phrases.push(p);
        }
    }
    if ecartes.is_empty() {
        return Ok((c, ecartes, phrases));
    }
    let ecarte = |salarie: &IdSalarie, debut: Jour, numero: Option<&NumeroContrat>| ecartes.iter().any(|e| e.salarie == *salarie && e.debut == debut && numero.is_none_or(|n| e.numero.as_ref() == Some(n)));
    if !etats.iter().any(|x| x.a_envoyer && c.vise(x) && !ecarte(&x.salarie, x.contrat.debut(), x.numero.as_ref())) {
        return Err(refus(format!("{} Rien n'est parti.", phrases.join(" "))));
    }
    let c = ChargeSignature {
        contrats: c.contrats.map(|l| l.into_iter().filter(|v| !ecarte(&v.salarie, v.debut, v.numero.as_ref())).collect()),
        avenants: c.avenants.map(|l| l.into_iter().filter(|a| !ecarte(&a.salarie, a.debut, a.numero.as_ref())).collect()),
        ..c
    };
    Ok((c, ecartes, phrases))
}

/// Ce que la reponse d'un depart dit des papiers ecartes (`ecarter`) : « Ne part pas : … » ; rien sans eux.
fn ecartes_dits(phrases: &[String]) -> Option<String> {
    (!phrases.is_empty()).then(|| format!("Ne part pas : {}", phrases.join(" ")))
}

/// `contrats-imprimer` (`signature::contrats_imprimer`) : les contrats choisis et les avenants coches, imprimes ensemble ;
/// sans contrat choisi, seuls les avenants s'impriment. `qui` : la ligne du journal (l'horloge d'une compagnie fictive
/// passe le sien). La boite ne s'y releve pas : elle l'a ete a l'ouverture de la boite (`boite_ouverte`), et l'horloge
/// ne releve rien.
pub(crate) fn contrats_imprimer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeSignature, qui: &str) -> R<Imprimes> {
    c.aucun_coche()?;
    let etats_des_contrats = signature_apercu(ctx, compagnie, c.mois, None)?.contrats;
    // Un papier imprime qui attend et pose sa question ne se refait pas sans sa reponse ; les autres partent.
    let (c, ecartes, pas_partis) = ecarter(c, &etats_des_contrats, None)?;
    // Le meme chemin que l'envoi : un avenant qui attend et dit ce que dit l'engagement se reimprime tel quel, il ne se
    // refait pas (`avenants_a_envoyer`).
    let avenants = avenants_a_envoyer(ctx, compagnie, c.avenants(), &etats_des_contrats)?;
    let choisis = c.choisis(&ecartes);
    refuser_les_contrats_partis(&etats_des_contrats, &choisis)?;
    let choisis = (c.contrats_choisis() || avenants.is_empty()).then_some(&choisis);
    let impression = crate::gestes::signature::contrats_imprimer(ctx, compagnie, c.mois, choisis, &avenants, qui)?;
    // Chaque piece imprimee par son numero, comme l'ecran la coche.
    let quoi: Vec<String> = impression
        .contrats
        .iter()
        .map(|x| contrat_dit(x.numero.as_ref()))
        .chain(impression.avenants.iter().map(|x| format!("{} au {}", avenant_dit(x.avenant), contrat_dit(x.numero.as_ref()))))
        .collect();
    let quoi = quoi.join(", ");
    let phrase = socle::phrase!("À imprimer, puis à faire signer en main propre : {}.", quoi);
    // Ce qui ne part pas se dit une fois, avec le PDF (`a_savoir`).
    let dit = format!("à imprimer, puis à faire signer en main propre ({}).", quoi);
    let fichier_ecrit = crate::gestes::signature::pdf_a_imprimer(ctx, &impression.pdf, "Fichier écrit", dit)?.sachant(ecartes_dits(&pas_partis).into_iter().collect());
    Ok(Imprimes { phrase, fichier_ecrit, impression })
}

/// « contrat n° 12 », ou « contrat sans numéro ».
fn contrat_dit(numero: Option<&NumeroContrat>) -> String {
    engagement::numeros::numero_dit(numero, "contrat n° ", "", "contrat sans numéro")
}


/// « avenant n° 2 », ou « avenant sans numéro ».
fn avenant_dit(numero: Option<NumeroDAvenant>) -> String {
    engagement::numeros::numero_dit(numero, "avenant n° ", "", "avenant sans numéro")
}

/// `demander-signature` : faire signer, en un geste, les contrats choisis et les avenants coches. Tous les refus
/// d'abord, puis la boite et UNE preuve (le mot de passe tape, `motdepasse`, a l'enveloppe), puis les contrats
/// (`signature::demander_signature`) et les avenants (`envoyer_avenants`, un courriel par salarie). CE QUI PART EN
/// RAPPEL, l'etat des contrats du mois (`signature-apercu`, lu au journal) le dit, piece par piece : un contrat ou un
/// avenant qu'un courriel a deja demande ; la phrase les nomme.
pub(crate) fn demander_signature(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeSignature, motdepasse: Option<socle::secret::Secret>, ouvrir: Ouvrir) -> R<SignaturesDemandees> {
    if !signature_posee(ctx)? {
        return Err(refus(format!("{} Rien n'est parti.", SANS_SIGNATURE)));
    }
    c.aucun_coche()?;
    let mut etats_des_contrats = signature_apercu(ctx, compagnie, c.mois, None)?.contrats;
    let demande_du_mot_de_passe = c.demande(ctx)?;
    let mut preuve = Preuve::du_mot_de_passe(motdepasse);
    // Ce qui ne se refait pas encore ne part pas ; le reste part. La question du papier imprime sans reponse d'abord,
    // avant le releve, qui ecrit : un geste qui refuse n'ecrit rien.
    let (mut c, mut ecartes, mut pas_partis) = ecarter(c, &etats_des_contrats, None)?;
    // Un papier parti par courriel qui se refait : la boite se releve, apres le mot de passe (le releve renvoie le
    // contresigne : il ne se fait pas sur un mot de passe faux) ; s'il rate, ce papier ne part pas.
    if etats_des_contrats.iter().any(|x| se_releve_avant(&c, x)) && crate::ouverture::boite_liee(ctx)? {
        preuve = Preuve { donnee: Some(verifier_preuve(ctx, Some(&preuve), &demande_du_mot_de_passe)?), ..Preuve::default() };
        let rate;
        (etats_des_contrats, rate) = releve_avant_de_refaire(ctx, compagnie, &c, std::mem::take(&mut etats_des_contrats))?;
        let (reste, e, p) = ecarter(c, &etats_des_contrats, rate.as_deref())?;
        c = reste;
        ecartes.extend(e);
        pas_partis.extend(p);
    }
    let avenants = c.avenants();
    // Sans contrat ni avenant coche, tous ceux a envoyer partent ; sauf quand seuls des contrats signes se renvoient.
    let des_contrats = c.contrats_choisis() || (avenants.is_empty() && c.renvois().is_empty());
    // Un avenant sans objet ou une date d'effet illisible refuse le tout, avant que rien ne parte ; de meme un contrat
    // signe a renvoyer dont le dossier ou l'adresse manque.
    avenants_a_envoyer(ctx, compagnie, avenants, &etats_des_contrats)?;
    let renvoi = match socle::forme::AuMoinsUn::de(c.renvois().to_vec()) {
        None => None,
        Some(qui) => Some(crate::archives::renvoi_des_contrats_signes(ctx, qui, c.mois)?),
    };
    let mut r = ContratsEnvoyes::default();
    if des_contrats {
        let choisis = c.choisis(&ecartes);
        refuser_les_contrats_partis(&etats_des_contrats, &choisis)?;
        let demande = crate::gestes::signature::DemandeDeSignature { mois: c.mois, choisis, etats_des_contrats: &etats_des_contrats, avenants_ensuite: avenants.len() };
        // Un refus se dit d'abord : la boite et la preuve ne se demandent que pour ce qui part.
        let verifiee = crate::gestes::signature::verifier_demande(ctx, compagnie, &demande)?;
        preuve = Preuve { donnee: Some(verifier_preuve(ctx, Some(&preuve), &demande_du_mot_de_passe)?), ..Preuve::default() };
        let mut client = ouvrir()?;
        r = crate::gestes::signature::demander_signature(ctx, compagnie, &demande, client.as_mut())?;
        r.avertissements.splice(0..0, verifiee.avertissements);
    }
    let n_contrats = r.contrats.len();
    let mut n_avenants = 0;
    if !avenants.is_empty() {
        let (av, avertissements) = envoyer_avenants(ctx, compagnie, avenants, &etats_des_contrats, &preuve, &demande_du_mot_de_passe, ouvrir)?;
        n_avenants = av.avenants.len();
        r.partis.extend(av.partis);
        r.contrats.extend(av.avenants);
        r.avertissements.extend(avertissements);
    }
    // LE CONTRAT SIGNE RENVOYE AU SALARIE (`renvois`) : son exemplaire signe du mois, par courriel, le mot de passe verifie.
    let mut renvoyes = None;
    if let Some(d) = &renvoi {
        preuve = Preuve { donnee: Some(verifier_preuve(ctx, Some(&preuve), &demande_du_mot_de_passe)?), ..Preuve::default() };
        renvoyes = Some(crate::archives::renvoyer_les_contrats_signes(ctx, d, &preuve, ouvrir)?);
    }
    let quoi = crate::gestes::signature::contrats_et_avenants(n_contrats, n_avenants);
    r.avertissements.extend(ecartes_dits(&pas_partis));
    let avertissements = r.avertissements.join(" ");
    // Chaque piece dit si elle est partie en rappel (`relance`, que le journal note) : toutes, la phrase dit « relancé » ;
    // quelques-unes, elle les nomme.
    let rappels: Vec<String> = r
        .contrats
        .iter()
        .filter(|x| x.relance == Some(true))
        .map(|x| if x.piece() != journal::PieceDuContrat::Contrat { format!("{} au {}", avenant_dit(x.avenant), contrat_dit(x.numero.as_ref())) } else { contrat_dit(x.numero.as_ref()) })
        .collect();
    let s = if n_contrats + n_avenants > 1 { "s" } else { "" };
    let fait = if !rappels.is_empty() && rappels.len() == r.contrats.len() {
        format!("relancé{}", s)
    } else if !rappels.is_empty() {
        format!("envoyé{} à la signature, dont en rappel : {}", s, rappels.join(", "))
    } else {
        format!("envoyé{} à la signature", s)
    };
    let mut phrases = Vec::new();
    if n_contrats + n_avenants > 0 {
        phrases.push(socle::phrase!("{} {}.", quoi, fait));
    }
    if let Some(r) = renvoyes {
        phrases.push(socle::phrase!("{}", r));
    }
    phrases.push(socle::phrase!("{}", avertissements));
    // LE SIMULATEUR REPOND DANS LE GESTE : les salaries d'une compagnie fictive signent aussitot, et la vraie releve lit
    // leur reponse (`releve_signatures::boite_des_signatures`).
    let mut signatures = None;
    if compagnie::demo::branchement(&ctx.racine)?.joue() {
        let releve = crate::gestes::releve_signatures::relever_signatures(ctx, None, None, INTERFACE)?;
        let resume = releve.resume();
        if !resume.is_empty() {
            phrases.push(socle::phrase!("{}.", resume.trim_end_matches('.')));
        }
        signatures = Some(releve.dite());
    }
    let titre = match (n_contrats, n_avenants) {
        (0, 0) => "Contrat signé renvoyé",
        (1, 0) => "Contrat à signer",
        (_, 0) => "Contrats à signer",
        (0, 1) => "Avenant à signer",
        (0, _) => "Avenants à signer",
        _ => "Contrats et avenants à signer",
    };
    let ContratsEnvoyes { partis, contrats, avertissements } = r;
    Ok(SignaturesDemandees { phrase: Phrase::jointes(phrases.into_iter().filter(|p| !p.est_vide()), " "), titre, partis, contrats, avertissements, signatures })
}

/// Les avenants, regroupes par salarie.
fn par_salarie(avenants: Vec<UnAvenant>) -> Vec<(droit::contexte::IdSalarie, Vec<UnAvenant>)> {
    let mut par_salarie: Vec<(droit::contexte::IdSalarie, Vec<UnAvenant>)> = Vec::new();
    for un in avenants {
        match par_salarie.iter_mut().find(|(k, _)| *k == un.salarie) {
            Some((_, l)) => l.push(un),
            None => par_salarie.push((un.salarie.clone(), vec![un])),
        }
    }
    par_salarie
}

/// LES AVENANTS A ENVOYER, verifies avant que rien ne parte : celui d'un contrat dont un avenant attend sa signature
/// (`etats`, l'etat des contrats du mois que `signature-apercu` lit au journal) repart tel quel (`avenant_repris`) ; les
/// autres sont neufs (`avenant_neuf`). Regroupes par salarie.
fn avenants_a_envoyer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, voulus: &[AvenantVoulu], etats: &[ContratASigner]) -> R<Vec<(droit::contexte::IdSalarie, Vec<UnAvenant>)>> {
    let mut avenants = Vec::new();
    for v in voulus {
        let numero = v.numero.as_ref();
        let attend = etats
            .iter()
            .find(|c| c.salarie == v.salarie && c.contrat.debut() == v.debut && numero.is_none_or(|n| c.numero.as_ref() == Some(n)))
            .filter(|c| c.avenant_attendu && !c.caduc);
        avenants.push(match attend {
            Some(c) => avenant_repris(ctx, c)?,
            None => avenant_neuf(ctx, compagnie, v)?,
        });
    }
    Ok(par_salarie(avenants))
}

/// L'AVENANT NEUF : sa lecture (`avenant_lu`, celle de `avenant-apercu`) dit ce qui change ; un avenant sans objet ou une date d'effet
/// illisible se refuse, rien n'est ecrit.
fn avenant_neuf(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &AvenantVoulu) -> R<UnAvenant> {
    // `numero` (celui que `signature-apercu` rend) et `mois` (celui de l'ecran) disent QUEL contrat du jour : facultatifs.
    let apercu = avenant_lu(ctx, compagnie, &ChargeAvenant { salarie: v.salarie.clone(), debut: v.debut, numero: v.numero.clone(), mois: v.mois })?;
    if apercu.modifications.is_empty() {
        return Err(refus(format!(
            "{}, contrat du {} : le contrat signé dit déjà ce que dit l'engagement, pas d'avenant à faire. Rien n'est parti.",
            apercu.nom,
            v.debut.jj_mm_aaaa()
        )));
    }
    // La date d'effet dite, sinon celle que l'apercu propose (la premiere modification).
    let effet = match v.effet {
        Some(dite) => dite,
        None => apercu.effet,
    };
    Ok(UnAvenant {
        salarie: apercu.salarie,
        debut: apercu.bornes.debut(),
        mois: apercu.mois,
        contrat: apercu.contrat,
        numero: apercu.numero,
        date_contrat: Some(apercu.date_contrat),
        effet,
        modifications: apercu.modifications,
        destinataire: apercu.destinataire,
        repris: None,
        // Un seul papier attend sa signature : l'avenant qui attend et se refait l'est par celui-ci (`avenant_remplace`).
        remplace: apercu.remplace,
    })
}

/// L'AVENANT REPRIS : celui que `signature-apercu` montre en attente pour le contrat `c`. Il repart tel qu'il est parti
/// (son PDF, ses modifications) ; un courriel l'a deja demande, c'est un rappel ; parti imprime seulement, c'est un
/// envoi par courriel comme un autre, qui le dit.
fn avenant_repris(ctx: &Contexte, c: &ContratASigner) -> R<UnAvenant> {
    let qui = ctx.nomme(&c.salarie);
    let Some(a) = &c.avenant else {
        return Err(refus(format!("Le contrat de {} du {} n'a aucun avenant en attente de signature. Rien n'est parti.", qui, c.contrat.debut().jj_mm_aaaa())));
    };
    let parti = |quoi: &str| refus(format!("L'avenant parti du contrat de {} du {} ne dit pas {} : il ne repart pas tel quel, il se refait. Rien n'est parti.", qui, c.contrat.debut().jj_mm_aaaa(), quoi));
    let deja = if c.avenant_par_courriel { DejaParti::ParCourriel } else { DejaParti::Imprime { le: a.quand } };
    Ok(UnAvenant {
        salarie: c.salarie.clone(),
        debut: c.contrat.debut(),
        mois: a.mois,
        contrat: a.contrat.clone(),
        numero: a.numero.ok_or_else(|| parti("son numéro"))?,
        date_contrat: None,
        effet: a.effet.ok_or_else(|| parti("sa date d'effet"))?,
        modifications: a.modifications.clone(),
        destinataire: c.destinataire.clone(),
        repris: Some(Repris { fichier: a.fichier.clone(), deja }),
        remplace: None,
    })
}

/// Les avenants voulus, verifies (`avenants_a_envoyer`, sur `etats`, l'etat des contrats du mois que `signature-apercu`
/// lit au journal), puis la boite, la preuve, et `signature::envoyer_avenants`. UN SALARIE SANS COURRIEL n'empeche pas
/// les autres : ses avenants ne partent pas, ils se nomment dans le second terme (la phrase de
/// `signature::avenants_sans_courriel_dit`) ; refus si aucun avenant coche n'a de courriel.
pub(crate) fn envoyer_avenants(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    voulus: &[AvenantVoulu],
    etats: &[ContratASigner],
    preuve: &Preuve,
    demande: &compagnie::demande::DemandeDuMotDePasse,
    ouvrir: Ouvrir,
) -> R<(crate::gestes::signature::Avenants, Vec<String>)> {
    if voulus.is_empty() {
        return Err(refus("Aucun avenant coché. Rien n'est parti."));
    }
    // La porte du branchement, avant de rien lire.
    compagnie::demo::branchement(&ctx.racine)?.ouvrir()?;
    let (par_salarie, sans): (Vec<_>, Vec<_>) = avenants_a_envoyer(ctx, compagnie, voulus, etats)?.into_iter().partition(|(_, aa)| aa.iter().all(|a| a.destinataire.is_some()));
    let noms_sans: Vec<String> = sans.iter().map(|(k, _)| ctx.nomme(k)).collect();
    if par_salarie.is_empty() {
        return Err(refus(format!("{} Rien n'est parti.", crate::gestes::signature::avenants_sans_courriel_dit(&noms_sans))));
    }
    let mut avertissements: Vec<String> = par_salarie.iter().flat_map(|(k, aa)| aa.iter().filter_map(|a| a.deja_parti(&ctx.nomme(k)))).collect();
    if !noms_sans.is_empty() {
        avertissements.push(crate::gestes::signature::avenants_sans_courriel_dit(&noms_sans));
    }
    crate::gestes::signature::controler_avenants(ctx, &par_salarie)?;
    verifier_preuve(ctx, Some(preuve), demande)?;
    let mut client = ouvrir()?;
    Ok((crate::gestes::signature::envoyer_avenants(ctx, compagnie, &par_salarie, client.as_mut())?, avertissements))
}

// ------------------------------------------------------------------ signature-apercu

/// `signature-apercu` : les contrats du mois et l'etat de leur demande de signature, ce que ses deux boites en font et
/// disent (la signature d'un clic quand une boite courriel est liee, leurs listes vides), et ce que l'envoi dira des
/// contrats dont le salarie n'a pas de courriel. `seulement` : les salaries choisis d'ailleurs, dont seuls les contrats
/// partent si l'on ne decoche rien ; aucun, tous ceux a envoyer.
pub(crate) fn signature_apercu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, seulement: Option<&[IdSalarie]>) -> R<ApercuSignature> {
    let lu = envois::journal::lu(&ctx.racine)?;
    let departs = lu.departs;
    // REGARDER NE SE REFUSE PAS : ce qui empeche de lire les contrats du mois entier se dit une fois, en tete de la boite,
    // et la boite repond, vide ; seul le disque qui refuse remonte.
    let mut en_tete: Vec<String> = Vec::new();
    let lus = match socle::echec::ou_son_refus(crate::etapes::etats_des_papiers(ctx, compagnie, mois))? {
        Ok(papiers) => socle::echec::ou_son_refus(documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois, None, &departs))?.map(|(_data, paies)| (papiers, paies)),
        Err(e) => Err(e),
    };
    let (papiers, paies) = match lus {
        Ok(lus) => lus,
        Err(e) => {
            en_tete.push(e.phrase);
            (std::collections::HashMap::new(), Vec::new())
        }
    };
    let mut m = Moteur::nouveau(ctx, compagnie);
    let g = m.globales()?;
    let demandes_par_courriel = etats::contrats_demandes_par_courriel(&departs);
    let boite_liee = crate::ouverture::boite_liee(ctx)?;
    // Sans la signature de l'employeur, rien ne part se faire signer : ni le depart, ni la relance (`demander_signature`).
    let signee = signature_posee(ctx)?;
    let mut contrats = Vec::new();
    let mut plus_a_signer: Vec<String> = Vec::new();
    // Ce que l'ecran montre de chaque contrat (son rang), chaque contrat en une phrase, et ce qu'ont tous les contrats
    // (`tout`) et les contrats coches d'avance (`coches`) a donner aux boutons du bas.
    let mut rangs: Vec<RangDeLaSignature> = Vec::new();
    let mut phrases: Vec<String> = Vec::new();
    let (mut tout, mut coches) = (PartDuContrat::default(), PartDuContrat::default());
    for p in &paies {
        // SEUL UN CONTRAT ECRIT SE FAIT SIGNER ICI (`engagement::contrat_a_signer`) ; un contrat signe hors du logiciel
        // (`engagement::signe_ailleurs`) n'y vient que pour son avenant, a faire ou attendu.
        let ailleurs = engagement::signe_ailleurs(&ctx.lu, &p.engagement)?;
        if !ailleurs && !engagement::contrat_a_signer(&ctx.lu, &p.engagement)? {
            continue;
        }
        let k: envois::etats::Paire = (p.salarie.id.clone(), p.engagement.numero.clone());
        // SA SEULE DECISION, ou ce qui la tient : dit sur ce contrat seul, comme ce qui ne se compare pas.
        let (papier, ne_se_lit_pas) = match p.engagement.numero.as_ref().and_then(|n| papiers.get(&(p.salarie.id.clone(), n.clone()))) {
            Some(Ok(e)) => (Some(e), None),
            Some(Err(e)) => (None, Some(e.phrase.clone())),
            None => (None, None),
        };
        let mut etat = crate::etapes::etat_signature(papier, g.avenants.get(&k), ailleurs);
        if ne_se_lit_pas.is_some() {
            etat.inconnu = ne_se_lit_pas;
        }
        // L'AVENANT QUI N'ATTEND PLUS (`EtatDesPapiers::n_attend_plus`) : la boite le dit, en une phrase.
        if let Some(d) = papier.and_then(|e| e.n_attend_plus.as_ref()) {
            plus_a_signer.push(format!(
                "{} : l'{} parti le {} n'est plus à signer, rien de ce qui a changé ne demande un avenant.",
                crate::nom_a_l_ecran(&p.salarie, &p.salarie.id),
                avenant_dit(d.avenant),
                d.le.jour().jj_mm()
            ));
        }
        if ailleurs && !etat.caduc && !etat.avenant_attendu() && etat.inconnu.is_none() {
            continue;
        }
        let nom = crate::nom_a_l_ecran(&p.salarie, &p.salarie.id);
        let contrat = p.engagement.contrat();
        let debut = contrat.debut();
        // CE QUE LA BOITE EN FAIT. On compare toujours au dernier papier signe, et seul le plus recent attend sa signature.
        // Un contrat a envoyer (jamais parti, ou un papier a refaire) se coche : le contrat pas signe se refait en entier,
        // le contrat signe se modifie par un avenant (`en_avenant`). Sa ligne ne porte que sa pastille, qui ouvre le
        // papier qu'elle nomme, et sa part : ce qu'il ajoute a la charge de chaque bouton du bas quand il est coche.
        let parti = etat.fait;
        let (recu, caduc) = (etat.recu.is_some(), etat.caduc);
        let avenant_en_attente = etat.avenant_attendu();
        let en_attente = etat.attend.is_some();
        // Un contrat dont ce qui est parti ne se compare pas (ou ne se lit pas) ne part pas d'ici : sa pastille le dit.
        let a_envoyer = etat.inconnu.is_none() && (caduc || (!recu && parti.is_none()));
        let par = etat.par;
        // LE PAPIER QUI ATTEND (`EtatDesPapiers::attend`) : l'avenant (son numero) ou le contrat, et quand il est parti.
        let attend = etat.attend.clone();
        let numero = p.engagement.numero.clone();
        let demande_par_courriel = demandes_par_courriel.contains(&k);
        // L'avenant qui attend : un courriel l'a deja demande (la demande qui attend et ses rappels, `EtatDesPapiers::demandes`).
        let avenant_par_courriel = avenant_en_attente && papier.is_some_and(|e| e.demandes.iter().any(|d| d.par_courriel));
        // IL PART EN CONTRAT (le premier, ou celui qui refait le contrat pas signe), ou en avenant au contrat signe
        // (`en_avenant`), sous son numero, qui distingue deux contrats du meme salarie qui commencent le meme jour.
        let en_avenant = caduc && !etat.contrat_a_refaire;
        let vise = ContratVise { salarie: p.salarie.id.clone(), debut, numero: numero.clone() };
        let papier_vise = |avenant: Option<NumeroDAvenant>| PapierVise { salarie: p.salarie.id.clone(), debut, numero: numero.clone(), avenant };
        // CE QUI PARTIRAIT, tel qu'il partirait (`papier-apercu`, depuis la meme charge) : l'avenant, a sa date d'effet,
        // ou le contrat, neuf ou refait.
        let depart = a_envoyer.then(|| {
            if en_avenant {
                ChargeSignature::des_avenants(mois, vec![AvenantVoulu { salarie: p.salarie.id.clone(), debut, numero: numero.clone(), mois: Some(mois), effet: None }])
            } else {
                ChargeSignature::des_contrats(mois, vec![vise.clone()])
            }
        });
        // LE PAPIER IMPRIME QUI SE REFAIT : remis en main propre, il a pu revenir signe sans que le logiciel le sache. Le
        // bouton qui le fait partir (imprimer, envoyer) pose d'abord la question ; sans sa reponse, il ne part pas
        // (`ecarter`).
        let a_demander = attend.as_ref().filter(|_| etat.a_demander && a_envoyer).map(|a| (a.avenant, a.le.jour()));
        let suivant = papier.map(|e| e.avenant_suivant);
        let question = a_demander.map(|(avenant, le)| question_du_papier(&nom, mois, avenant, le, vise.clone(), papier.and_then(|e| e.signe.as_ref()).and_then(|s| s.avenant)));
        // SA PASTILLE : ou en est le papier, dans les mots de la compagnie ; le pourquoi est dans la frise.
        let destinataire = p.salarie.email.dite().cloned();
        let sans_courriel = boite_liee && a_envoyer && destinataire.is_none();
        let pastille = pastille_du_contrat(&etat, papier, a_demander, suivant, sans_courriel, a_envoyer, &crate::etapes::Echeances::de(ctx, p, papier)?, ctx.aujourdhui);
        // LE PAPIER QUE LA PASTILLE NOMME, et qu'un clic ouvre : ce qui partirait, tel qu'il partirait (`papier-apercu`) ;
        // le papier parti qui attend, ou pose sa question ; le dernier papier signe, son exemplaire contresigne s'il
        // s'est ecrit (`piece-partie`).
        let parti_ou_signe = if a_demander.is_some() {
            attend.as_ref()
        } else if caduc || (a_envoyer && parti.is_none()) {
            None
        } else {
            attend.as_ref().or(papier.and_then(|e| e.signe.as_ref())).or(papier.and_then(|e| e.dernier.as_ref()))
        };
        let mut actions: Vec<crate::etapes::Action> = Vec::new();
        let mut gestes_du_rang: Vec<GesteDeLaBoite> = Vec::new();
        let voir = match (parti_ou_signe, &depart) {
            (Some(x), _) => fichier_du_papier(&lu.lignes, x, &p.salarie.id, numero.as_ref())
                .map(|(mois, fichier)| crate::etapes::action(Route::PiecePartie, crate::documents::ChargePiecePartie { mois, fichier }, None, "Ouvrir".into())),
            (None, Some(d)) => Some(crate::etapes::action(Route::PapierApercu, papier_du_depart(d), None, "Ouvrir".into())),
            (None, None) => None,
        };
        // Sans pastille pour le nommer, il s'ouvre par son bouton.
        let pastille_ouvre = match pastille {
            Some(_) => voir,
            None => {
                actions.extend(voir);
                None
            }
        };
        // LA QUESTION DE SA LIGNE (« signé ou pas ? ») y a sa reponse : revenu signe, il se note ici ; non, il se refait.
        if let Some((avenant, _)) = a_demander {
            let recu = ChargeRecu { mois, recus: Some(vec![papier_vise(avenant)]), retires: None };
            gestes_du_rang.push(GesteDesRecus::avec_cases(Route::ContratRecu, recu, NOTER_SIGNE, Vec::new(), PartDuContrat::default(), crate::SansCharge {}).parmi(ChargeDeLaBoite::Recus, |v| v, |x| x));
        }
        // SES VERSIONS, des qu'un papier en est parti.
        actions.extend(numero.clone().filter(|_| papier.is_some_and(|e| e.dernier.is_some() || e.signe.is_some())).map(|n| {
            crate::etapes::action(Route::VersionsDuContrat, ChargeVersions { mois, salarie: p.salarie.id.clone(), debut, numero: n }, None, "Autres versions".into())
        }));
        // SA PART, bouton par bouton. Imprimer et envoyer : ce qui est a envoyer, et ce qui attend sa signature (il se
        // reimprime tel quel, ou part par courriel : un rappel s'il y est deja parti). Envoyer, le contrat signe et a
        // jour : son exemplaire signe renvoye au salarie (la boite posee, son courriel dit). Noter signe : le papier qui
        // attend ; noter non signe : le dernier papier signe, quand rien n'attend.
        let signe_a_jour = recu && !caduc && attend.is_none();
        let mut part = PartDuContrat::default();
        match (&depart, attend.as_ref().filter(|_| !caduc && etat.inconnu.is_none())) {
            (Some(d), _) => {
                part.contrats.extend(d.contrats.iter().flatten().cloned());
                part.avenants.extend(d.avenants().iter().cloned());
            }
            (None, Some(a)) if a.avenant.is_some() => part.avenants.push(AvenantVoulu { salarie: p.salarie.id.clone(), debut, numero: numero.clone(), mois: Some(mois), effet: None }),
            (None, Some(_)) => part.contrats.push(vise.clone()),
            (None, None) => {}
        }
        if signe_a_jour && boite_liee && destinataire.is_some() {
            part.renvois.push(p.salarie.id.clone());
        }
        // Un contrat a envoyer, coche pour partir, ne porte rien aux boutons qui notent : un clic sur eux n'ecrit que ce
        // que la compagnie y a coche pour noter. Ses papiers deja partis se notent dans la frise.
        if !a_envoyer {
            if let Some(a) = attend.as_ref() {
                part.recus.push(papier_vise(a.avenant));
            }
            if let Some(s) = papier.and_then(|e| e.signe.as_ref()).filter(|s| s.signe.is_some() && attend.is_none()) {
                part.retires.push(papier_vise(s.avenant));
            }
        }
        // SON RANG : son nom et sa periode, sa pastille, ses gestes ; sa case quand il a une part dans un bouton du bas ou
        // pose sa question, cochee d'avance quand il est a envoyer, de ceux des salaries choisis s'il en est.
        if let Some(x) = pastille.as_ref() {
            phrases.push(format!("{} ({}) : {}", nom, contrat_dit(numero.as_ref()), x.mots));
        }
        tout.ajouter(&part);
        let coche = (!part.est_vide() || question.is_some()).then(|| {
            let cochee = a_envoyer && seulement.is_none_or(|l| l.contains(&p.salarie.id));
            if cochee {
                coches.ajouter(&part);
            }
            let cle = match numero.as_ref() {
                Some(n) => format!("{} {} {}", p.salarie.id, debut.iso(), n),
                None => format!("{} {}", p.salarie.id, debut.iso()),
            };
            crate::ecran::CocheDuRang { cle, cochee, part, question }
        });
        rangs.push(RangDeLaSignature { pastille: pastille.clone(), pastille_ouvre, gestes: gestes_du_rang, actions, coche, ..RangDeLaSignature::dit(format!("{} — {}", nom, periode_dite(&contrat)), Vec::new()) });
        contrats.push(ContratASigner {
            salarie: p.salarie.id.clone(),
            destinataire,
            spectacle: p.titre()?,
            contrat,
            numero,
            demande_le: parti,
            par,
            demande_par_courriel,
            avenant_par_courriel,
            a_envoyer,
            en_avenant,
            en_attente,
            recu_le: etat.recu,
            caduc: etat.caduc,
            periode_dit: periode_dite(&contrat),
            avenant: etat.avenant.clone(),
            avenant_attendu: avenant_en_attente,
            a_relever: etat.a_relever,
            a_demander: a_demander.map(|(avenant, le)| format!("{} imprimé le {} a-t-il été signé ?", socle::texte::majuscule(&papier_dit(avenant)), le.jj_mm())),
            nom,
        });
    }
    let phrases: Vec<String> = phrases.into_iter().chain(en_tete.iter().cloned()).collect();
    // EN TETE DE LA BOITE : la signature d'un clic, la signature de l'employeur posee (sinon, pourquoi rien ne part se
    // faire signer, et ou la poser : ses mots sont aussi dans les phrases) ; une compagnie fictive, ou rien ne part ; ce
    // qui empeche de lire les contrats ; un avenant parti qui n'attend plus ; rien a faire
    // partir.
    use socle::ecran::EtatDEcran;
    let signature = boite_liee.then(|| {
        if signee {
            Encart::de(EtatDEcran::Information, "Signature d'un clic", "Le contrat part par courriel avec un bouton « Je signe » ; la réponse du salarié est relevée toute seule, et il reçoit son contrat contresigné.")
        } else {
            encart_sans_signature()
        }
    });
    let phrases: Vec<String> = phrases.into_iter().chain(signature.iter().filter(|_| !signee).map(Encart::en_ligne)).collect();
    let fictive = boite_liee && compagnie::demo::branchement(&ctx.racine)?.joue();
    let a_envoyer = contrats.iter().any(|c| c.a_envoyer);
    let mut encarts: Vec<Encart> = signature.into_iter().collect();
    if fictive {
        encarts.push(crate::ouverture::encart_fictive());
    }
    encarts.extend(en_tete.into_iter().chain(plus_a_signer).map(|x| Encart::de(EtatDEcran::Information, "", x)));
    if !a_envoyer {
        encarts.push(Encart::de(EtatDEcran::Information, "", "Aucun contrat à faire partir ce mois-ci."));
    }
    let demande = crate::coffre::rendue(&ctx.racine, ChargeSignature::des_contrats(mois, Vec::new()).demande(ctx)?)?;
    // LES BOUTONS DU BAS, chacun sur les contrats coches : il prend leur part dans ses cases. Envoyer : quand la boite
    // courriel et la signature de l'employeur sont posees (l'encart dit sinon pourquoi), et c'est lui le principal.
    let charge_des_contrats = ChargeSignature { avenants: Some(coches.avenants.clone()), renvois: Some(coches.renvois.clone()), ..ChargeSignature::des_contrats(mois, coches.contrats.clone()) };
    let cases_des_contrats = |renvoyer: bool| {
        let mut cases = vec![crate::declaration::cle!(ChargeSignature, contrats), crate::declaration::cle!(ChargeSignature, avenants)];
        if renvoyer {
            cases.push(crate::declaration::cle!(ChargeSignature, renvois));
        }
        cases.push(crate::declaration::cle!(ChargeSignature, non_signes));
        cases
    };
    // UN BOUTON N'EST LA QUE S'IL A SUR QUOI AGIR : un contrat de la liste qui a une part dans ses cases.
    let a_faire_partir = !tout.contrats.is_empty() || !tout.avenants.is_empty();
    let recus = ChargeRecu { mois, recus: Some(coches.recus.clone()), retires: None };
    let retires = ChargeRecu { mois, recus: None, retires: Some(coches.retires.clone()) };
    let envoyer = boite_liee && signee && (a_faire_partir || !tout.renvois.is_empty());
    let contrats_du_bas = |g: GesteDesContrats| g.parmi(ChargeDeLaBoite::Contrats, |v| v, |x| x);
    let recus_du_bas = |g: GesteDesRecus| g.parmi(ChargeDeLaBoite::Recus, |v| v, |x| x);
    let mut gestes: Vec<GesteDeLaBoite> = Vec::new();
    if !tout.recus.is_empty() {
        gestes.push(recus_du_bas(GesteDesRecus::avec_cases(Route::ContratRecu, recus, NOTER_SIGNE, vec![crate::declaration::cle!(ChargeRecu, recus)], coches.clone(), crate::SansCharge {})));
    }
    if !tout.retires.is_empty() {
        gestes.push(recus_du_bas(GesteDesRecus::avec_cases(Route::ContratRecu, retires, NOTER_NON_SIGNE, vec![crate::declaration::cle!(ChargeRecu, retires)], coches.clone(), crate::SansCharge {})));
    }
    if a_faire_partir {
        let g = GesteDesContrats::avec_cases(Route::ContratsImprimer, ChargeSignature { renvois: None, ..charge_des_contrats.clone() }, IMPRIMER, cases_des_contrats(false), coches.clone(), crate::SansCharge {});
        gestes.push(contrats_du_bas(if envoyer { g } else { g.principal() }));
    }
    if envoyer {
        gestes.push(contrats_du_bas(
            GesteDesContrats::avec_cases(Route::DemanderSignature, charge_des_contrats, if a_envoyer { ENVOYER_A_LA_SIGNATURE } else { REENVOYER_A_LA_SIGNATURE }, cases_des_contrats(true), coches, crate::SansCharge {})
                .principal()
                .exigeant(demande)
                .montrant_les_courriels(crate::imprevus::CircuitDesCourriels::Signature),
        ));
    }
    Ok(ApercuSignature {
        // Ce qui est a faire signer : les contrats a envoyer ; un contrat signe n'en est plus.
        phrase: match contrats.iter().filter(|c| c.a_envoyer).count() {
            0 => socle::phrase!("Aucun contrat à faire partir ce mois-ci."),
            n => socle::phrase!("Contrats à faire signer : {}.", n),
        },
        boite: crate::ecran::EcranEnBoite {
            titre: format!("Faire signer les contrats — {}", mois.libelle(socle::mois::Graphie::Accentuee)),
            fermer: crate::FERMER,
            se_ferme_apres_un_geste: false,
            ecran: EcranDeLaBoite { encarts, gestes, rangs, ..EcranDeLaBoite::vide() },
        },
        mois,
        contrats,
        phrases,
        releve: None,
    })
}

/// LA BOITE « FAIRE SIGNER LES CONTRATS » S'OUVRE SUR UN RELEVE : la boite courriel liee se releve d'abord
/// (`releve_signatures::relever_signatures`, sans mot de passe, comme l'ouverture du logiciel, contresigne renvoye
/// compris), et c'est l'etat lu apres lui que la boite montre : un papier revenu signe a l'instant y est signe, et son
/// avenant s'y propose. Ce qu'il a releve se dit (`releve`, sa phrase en tete des phrases), ses incidents dans les
/// avertissements ; un releve qui echoue, le disque compris, se dit de meme : regarder les contrats ne se refuse pas pour
/// lui (« Le logiciel est doux »). Seule la route le fait : l'horloge et les gestes lisent `signature_apercu`, qui ne
/// releve rien.
fn boite_ouverte(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, seulement: Option<&[IdSalarie]>) -> R<ApercuSignature> {
    let releve = if crate::ouverture::boite_liee(ctx)? {
        Some(match crate::gestes::releve_signatures::relever_signatures(ctx, None, None, INTERFACE) {
            Ok(r) => r,
            Err(e) => {
                let mut r = crate::gestes::releve_signatures::ReleveSignatures::nouvelle();
                r.incidents.push(format!("Signatures : {}", e.phrase));
                r
            }
        })
    } else {
        None
    };
    let mut apercu = signature_apercu(ctx, compagnie, mois, seulement)?;
    if let Some(r) = releve {
        // Ses incidents, une seule fois : en tete de la boite, dans ce qu'elle dit.
        apercu.boite.ecran.encarts.extend(r.incidents.iter().map(|x| Encart::de(socle::ecran::EtatDEcran::Information, "", x.clone())));
        let dite = r.dite();
        if !dite.releve.recues.is_empty() {
            apercu.phrases.insert(0, format!("{}.", dite.resume.trim_end_matches('.')));
        }
        apercu.releve = Some(dite);
    }
    Ok(apercu)
}

/// « du 02/11/2026 au 30/11/2026 », « depuis le 02/11/2026 » sans fin : une periode telle qu'une phrase la dit.
pub(crate) fn periode_dite(contrat: &PeriodeOuverte) -> String {
    match contrat.fin() {
        Some(f) => format!("du {} au {}", contrat.debut().jj_mm_aaaa(), f.jj_mm_aaaa()),
        None => format!("depuis le {}", contrat.debut().jj_mm_aaaa()),
    }
}

// ------------------------------------------------------------------ avenant-apercu

/// L'AVENANT D'UN CONTRAT, tel que la boite le montre : ce qu'il modifierait, article par article, l'ancien texte (celui de
/// la version sur laquelle le contrat est parti) et le nouveau (la paie validee) ; d'un contrat signe hors du logiciel,
/// chaque terme change dit en clair (`avenant_d_un_contrat_signe_ailleurs`). Rien n'est ecrit.
pub(crate) fn avenant_apercu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeAvenant) -> R<ApercuAvenant> {
    let brut = avenant_lu(ctx, compagnie, c)?;
    // LES ENVOIS QUE LA BOITE OUVRE, et la demande du mot de passe de chacun, depuis la charge qu'il enverra : l'avenant,
    // quand quelque chose change et que la boite courriel est posee (sans elle, il s'imprime avec les contrats) ; le
    // contrat refait, de plus, quand il n'a pas commence. L'avenant part avec la date d'effet que l'apercu propose, que
    // sa case laisse changer ; le mois de l'ecran dit QUEL contrat du jour (`avenant_neuf`).
    // Sans la signature de l'employeur, aucun envoi ne s'ouvre, et l'encart dit pourquoi (`demander_signature`).
    let sans_signature = !brut.modifications.is_empty() && brut.boite_liee && !signature_posee(ctx)?;
    let (envoyer, cases) = if brut.modifications.is_empty() || !brut.boite_liee || sans_signature {
        (None, Vec::new())
    } else {
        let avenant = AvenantVoulu { salarie: c.salarie.clone(), debut: c.debut, numero: c.numero.clone(), mois: c.mois, effet: Some(brut.effet) };
        let parties = PARTIES_D_UN_AVENANT.iter().map(|p| crate::fiches::PartieDeLaFiche::de(p, None)).collect();
        let cases = vec![crate::fiches::CaseDeLaFiche::de_rangees(crate::declaration::cle!(ChargeSignature, avenants), L_AVENANT, ValeurDeCase::de(&[&avenant]), parties)];
        let envoyer = ChargeSignature::des_avenants(brut.mois, vec![avenant]);
        let demande = crate::coffre::rendue(&ctx.racine, envoyer.demande(ctx)?)?;
        let principal = GesteDeLAvenant::avec_cases(Route::DemanderSignature, envoyer, ENVOYER_L_AVENANT, vec![crate::declaration::cle!(ChargeSignature, avenants)], crate::SansCharge {}, crate::SansCharge {})
            .principal()
            .exigeant(demande);
        (Some(principal), cases)
    };
    Ok(brut.dit(envoyer, cases, sans_signature))
}

/// L'AVENANT D'UN CONTRAT, lu : celui du contrat parti (`avenant_d_un_contrat_parti`), sinon celui d'un contrat signe hors
/// du logiciel ; ni l'un ni l'autre, la demande se refuse en disant pourquoi.
fn avenant_lu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeAvenant) -> R<AvenantLu> {
    Ok(match avenant_d_un_contrat_parti(ctx, compagnie, c)? {
        Some(a) => a,
        None => match avenant_d_un_contrat_signe_ailleurs(ctx, compagnie, c)? {
            Some(a) => a,
            None if c.numero().is_none() => {
                return Err(socle::echec::cle("Le numéro du contrat désigne le contrat parti dont l'avenant se fait, et la demande ne le dit pas. Rien n'est écrit.", "numero").reclasser(Classe::Manque));
            }
            None => {
                return Err(erreur(
                    Classe::Refuse,
                    format!("Aucun contrat n'est parti à la signature pour {} du {} : il n'y a rien à modifier.", c.salarie, c.debut.jj_mm_aaaa()),
                ))
            }
        },
    })
}

/// Ce que l'apercu d'un avenant sait avant de le dire (`AvenantLu::dit`).
struct AvenantLu {
    salarie: droit::contexte::IdSalarie,
    /// La periode du contrat que l'avenant modifie.
    bornes: PeriodeOuverte,
    nom: String,
    spectacle: String,
    periode: String,
    mois: Mois,
    contrat: Option<NumeroContrat>,
    date_contrat: Jour,
    signe: Option<Moment>,
    contrat_signe: Option<ContratSigneDit>,
    numero: NumeroDAvenant,
    effet: Jour,
    modifications: Vec<ArticleModifie>,
    /// L'avenant qui attend sa signature et que celui-ci refait (`avenant_remplace`) : le jour ou il est parti, et s'il
    /// est parti par courriel.
    remplace: Option<(Jour, bool)>,
    avenants: Vec<AvenantDit>,
    boite_liee: bool,
    destinataire: Option<droit::fiche::Courriel>,
}

/// LES AVENANTS DEJA PARTIS ET CE QUE LA BOITE EN DIT : signe, la ligne du journal le dit (`Papier::signe`, celui de son
/// numero) ; pas signe, il n'est plus a signer quand la decision le dit (`EtatDesPapiers::n_attend_plus`), sinon il
/// n'est pas encore revenu signe.
fn avenants_dits(deja: Vec<AvenantParti>, papiers: &[engagement::departs::Papier], etat: &engagement::etats::EtatDesPapiers) -> Vec<AvenantDit> {
    deja.into_iter()
        .map(|a| {
            let siens = || papiers.iter().filter(|p| p.avenant.is_some() && p.avenant == a.numero);
            let signe = siens().filter_map(|p| p.signe).next_back();
            let plus = etat.n_attend_plus.as_ref().is_some_and(|p| p.avenant.is_some() && p.avenant == a.numero);
            let dit = match signe {
                Some(s) => format!("signé le {}", s.dit()),
                None if plus => "plus à signer".to_string(),
                None => "pas encore revenu signé".to_string(),
            };
            let phrase = socle::phrase!("{} envoyé le {} — {}", socle::texte::majuscule(&avenant_dit(a.numero)), a.quand.dit(), dit);
            AvenantDit { parti: a, phrase }
        })
        .collect()
}

/// L'AVENANT QUE CELUI-CI REFAIT : celui qui attend sa signature, quand la decision sur les papiers dit de le refaire
/// (`AFaire::Avenant`, `EtatDesPapiers::attend`) ; un avenant a jour qu'on reimprime ou relance n'en remplace aucun. Le
/// jour ou il est parti, et s'il est parti par courriel.
fn avenant_remplace(etat: &engagement::etats::EtatDesPapiers) -> Option<(Jour, bool)> {
    let attend = etat.attend.as_ref().filter(|d| d.avenant.is_some() && matches!(etat.a_faire, engagement::etats::AFaire::Avenant { .. }))?;
    Some((attend.le.jour(), attend.par_courriel))
}

impl AvenantLu {
    /// L'apercu dit, en ecran : les encarts, le rang du contrat, un rang par modification, la case de l'envoi et les gestes
    /// (`envoyer` : l'envoi ouvert, et `cases`, sa case ; `sans_signature` : l'encart qui dit pourquoi rien ne part).
    fn dit(self, envoyer: Option<GesteDeLAvenant>, cases: Vec<crate::fiches::CaseDeLaFiche<&'static str>>, sans_signature: bool) -> ApercuAvenant {
        let n = self.modifications.len();
        let ailleurs = self.contrat_signe.is_some();
        // « n° 12 », ou « sans numéro ».
        let contrat = engagement::numeros::numero_dit(self.contrat.as_ref(), "n° ", "", "sans numéro");
        let ou_il_en_est = if ailleurs {
            "Signé hors de PuppetPaie.".to_string()
        } else if let Some(s) = self.signe {
            format!("Signé le {}.", s.dit())
        } else {
            format!("Envoyé le {}.", self.date_contrat.jj_mm_aaaa())
        };
        let avenants = self.avenants;
        let mut encarts = vec![if ailleurs && n > 0 {
            Encart::de(socle::ecran::EtatDEcran::Information, "", format!(
                "Le contrat a été signé hors de PuppetPaie : l'avenant n° {} ne cite aucun de ses articles, il dit en clair ce qui change, l'ancienne valeur et la nouvelle ; le reste du contrat ne change pas.",
                self.numero
            ))
        } else if ailleurs {
            Encart::de(socle::ecran::EtatDEcran::Information, "", "Aucun terme du contrat signé hors de PuppetPaie n'a changé : il n'y a rien à modifier.")
        } else if n > 0 {
            Encart::de(socle::ecran::EtatDEcran::Information, "", format!(
                "Le contrat signé se compare à l'engagement d'aujourd'hui : {}. L'avenant n° {} cite l'ancien texte et le nouveau ; le reste du contrat ne change pas.",
                if n > 1 { format!("{} articles ont changé", n) } else { "un article a changé".to_string() },
                self.numero
            ))
        } else {
            Encart::de(socle::ecran::EtatDEcran::Information, "", "Le contrat signé dit déjà tout ce que dit l'engagement : il n'y a rien à modifier.")
        }];
        // UN SEUL PAPIER ATTEND SA SIGNATURE : l'avenant qui attend et se refait l'est par celui-ci (`avenant_remplace`).
        if let Some((le, par_courriel)) = self.remplace.filter(|_| n > 0) {
            encarts.push(Encart::de(socle::ecran::EtatDEcran::Information, "", format!(
                "Cet avenant remplace celui {} le {} : c'est celui-ci qu'il faut signer.",
                if par_courriel { "envoyé" } else { "remis" },
                le.jj_mm()
            )));
        }
        if sans_signature {
            encarts.push(encart_sans_signature());
        }
        // Le contrat comme l'avenant le nomme (`{{avenant.reference}}`) : signe hors du logiciel, le papier ne porte
        // pas le numero que le logiciel lui a donne.
        let reference = if ailleurs { format!("commencé le {}", self.bornes.debut().jj_mm_aaaa()) } else { contrat };
        let phrase = socle::phrase!(
            "Avenant {} au contrat {} de {}, à effet du {} : {}.",
            self.numero,
            reference,
            self.nom,
            self.effet.jj_mm_aaaa(),
            socle::ecran::compte(n, "modification", "modifications")
        );
        // UNE MODIFICATION, UN RANG : l'article cite, l'ancien texte et le nouveau ; ou ce qui change, dit en clair.
        let modifications = self.modifications.iter().map(|m| match m.phrase.clone().filter(|_| m.en_clair()) {
            Some(phrase) => RangDeLAvenant::dit(m.article.clone(), vec![phrase]),
            None => {
                let titre = match m.numero {
                    Some(x) => format!("Article {} — {}", x, m.article),
                    None => m.article.clone(),
                };
                let cite = |textes: &[String]| textes.iter().map(|x| format!("« {} »", x)).collect::<Vec<_>>();
                let dit = std::iter::once("Avant :".to_string()).chain(cite(&m.avant)).chain(std::iter::once("Désormais :".to_string())).chain(cite(&m.apres)).collect();
                RangDeLAvenant::dit(titre, dit)
            }
        });
        // L'avenant tel qu'il partirait, a sa date d'effet proposee (`papier-apercu`) : seulement quand il modifie quelque chose.
        let voir = (n > 0).then(|| {
            let voulu = AvenantVoulu { salarie: self.salarie.clone(), debut: self.bornes.debut(), numero: self.contrat.clone(), mois: Some(self.mois), effet: Some(self.effet) };
            geste_du_voir(&ChargeSignature::des_avenants(self.mois, vec![voulu]), !cases.is_empty())
        });
        let parti = self.contrat.clone().map(|numero| {
            let charge = ChargePieces::du_carre(self.mois, self.salarie.clone(), numero, crate::etapes::ActeDuCarre::Contrat);
            crate::etapes::action(Route::PiecesParties, charge, None, "Ce qui est parti".into())
        });
        let contrat = RangDeLAvenant {
            dossiers: self.contrat_signe.into_iter().map(|d| crate::ecran::DossierDuRang { dit: d.phrase, ou: crate::ecran::OuEstLeDossier::Poste { chemin: d.chemin }, ouvrir: "Ouvrir son dossier" }).collect(),
            actions: parti.into_iter().collect(),
            ..RangDeLAvenant::dit(format!("{} — {}, {}", self.nom, self.spectacle, self.periode), std::iter::once(ou_il_en_est).chain(avenants.into_iter().map(|a| a.phrase.to_string())).collect())
        };
        let gestes = voir
            .map(|g| g.parmi(ChargeDeLaBoite::Papier, |x| x, |x| x))
            .into_iter()
            .chain(envoyer.map(|g| g.parmi(ChargeDeLaBoite::Contrats, |x| x, |x| x)))
            .collect();
        let ecran = EcranDeLAvenant { encarts, rangs: std::iter::once(contrat).chain(modifications).collect(), cases, gestes, ..EcranDeLAvenant::vide() };
        ApercuAvenant { phrase, boite: crate::ecran::EcranEnBoite { titre: format!("Avenant au contrat {}", reference), fermer: crate::FERMER, se_ferme_apres_un_geste: true, ecran } }
    }
}


/// L'AVENANT DU CONTRAT PARTI DE `v` MODIFIE-T-IL UN ARTICLE (`engagement::etats::AvenantModifie`) ? Ce qu'imprimerait
/// `avenant-apercu` (`ComparaisonDuContrat`) : la decision et ce que l'avenant imprime lisent la meme chose.
///
/// La decision sur les papiers (`engagement::etats::etat_des_papiers`) l'appelle : rien ici ne la redemande.
pub(crate) fn avenant_modifie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &engagement::etats::Valide, depuis: engagement::stock::VersionDeLEngagement) -> R<bool> {
    let o = v.objet();
    let salarie = o.carte().salarie.clone().ok_or_else(|| ::engagement::carte::manque(::engagement::saisie::Champ::Salarie))?;
    let numero = o.carte().numero.clone().ok_or_else(|| socle::fichiers::absent("numero"))?;
    let debut = engagement::debut_brut(&o.brut).ok_or_else(|| ::engagement::carte::manque(::engagement::saisie::Champ::Debut))?;
    let Some(parti) = ContratPartiLu::de(ctx, &salarie, debut, &numero)? else { return Ok(false) };
    Ok(!parti.comparer(ctx, compagnie, depuis)?.modifications.is_empty())
}

/// UN CONTRAT PARTI D'ICI, et l'engagement qui le porte aujourd'hui : ce que la comparaison d'un avenant lit
/// (`comparer`).
struct ContratPartiLu {
    salarie: droit::contexte::IdSalarie,
    debut: Jour,
    numero: engagement::numeros::NumeroContrat,
    parti: envois::etats::Parti,
    departs: engagement::departs::Departs,
    siens: engagement::etats::Valide,
}

/// CE QUI CHANGE entre un papier parti d'un contrat et son engagement present (`ContratPartiLu::comparer`) : les articles
/// modifies, leur date d'effet, et la paie presente comparee.
struct ComparaisonDuContrat {
    paie: engagement::calcul::Paie,
    effet: Jour,
    modifications: Vec<ArticleModifie>,
}

impl ContratPartiLu {
    /// `None` : aucun contrat de ce numero n'est parti.
    fn de(ctx: &Contexte, salarie: &droit::contexte::IdSalarie, debut: Jour, numero: &engagement::numeros::NumeroContrat) -> R<Option<ContratPartiLu>> {
        let journal = envois::journal::lu(&ctx.racine)?;
        let Some(parti) = envois::etats::contrat_parti(&journal.lignes, &journal.departs, salarie, Some(numero)) else { return Ok(None) };
        let Some(numero) = parti.numero.clone() else {
            return Err(erreur(Classe::Refuse, format!("Le contrat parti de {} du {} ne porte pas de numéro : il ne se compare pas à l'engagement.", salarie, debut.jj_mm_aaaa())));
        };
        // L'ENGAGEMENT DE CE CONTRAT, par son numero, ou qu'il soit ecrit maintenant.
        let siens = engagement::etats::valide_du_contrat(ctx, salarie, &numero)?.ok_or_else(|| aucun_contrat(salarie, &debut, parti.mois))?;
        Ok(Some(ContratPartiLu { salarie: salarie.clone(), debut, numero, parti, departs: journal.departs, siens }))
    }

    /// CE QUE L'ENGAGEMENT PRESENT CHANGE A CE QUE DISAIT LE PAPIER parti sur la version `depuis`.
    fn comparer(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, depuis: engagement::stock::VersionDeLEngagement) -> R<ComparaisonDuContrat> {
        let ContratPartiLu { salarie, debut, numero: numero_parti, parti, departs, siens } = self;
        let mois_parti = parti.mois;
        // La paie presente se lit au mois de ses dates (`mois_de_sa_paie`) : le mois parti, ou celui ou un report de ses
        // dates l'a fait passer.
        let mois_paie = siens.mois_de_sa_paie(mois_parti, &ctx.lu.catalogues)?;
        let (_data, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois_paie, None, departs)?;
        // La paie de CE contrat : celle qui porte son numero.
        let i = etats::paie_du_contrat(&paies, salarie, numero_parti)?.ok_or_else(|| aucun_contrat(salarie, debut, mois_parti))?;
        // L'ANCIEN TEXTE : celui que disait le papier (le contrat, ou son avenant). Ce qui change se compare au mois ou le
        // contrat change (`engagement::etats::mois_du_changement`) : un contrat au mois qui change a partir d'un mois
        // d'apres celui de sa paie se compare ce mois-la. Le jour de l'effet : `effet_de_l_avenant`.
        let passee = engagement::etats::version_du_papier(siens, depuis)?;
        // Le jour ou le papier de cette version est parti (le signe d'abord ; sinon celui qui attend) : l'ancien texte cite la
        // fiche Employeur de ce jour-la (`ent_du_contrat_parti`). Une ancienne ligne qui ne disait pas sa version se retrouve
        // comme `version_dite` la retrouve.
        let de_cette_version: Vec<&engagement::departs::Papier> =
            departs.papiers(salarie, numero_parti).iter().filter(|p| engagement::etats::version_dite(siens, p) == Some(depuis)).collect();
        let parti_le = de_cette_version
            .iter()
            .rev()
            .find(|p| p.signe.is_some())
            .or(de_cette_version.last())
            .map(|p| p.le.jour())
            .ok_or_else(|| engagement::etats::papier_sans_version(siens))?;
        let mois_effet = engagement::etats::mois_du_changement(ctx, compagnie, siens, passee)?.filter(|m| *m > mois_paie);
        let (paies, i, mois_compare) = match mois_effet {
            Some(me) => {
                let (_d, ps) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, me, None, departs)?;
                let j = etats::paie_du_contrat(&ps, salarie, numero_parti)?
                    .ok_or_else(|| erreur(Classe::Refuse, format!("Aucune paie de {} en {} pour le contrat n° {}.", salarie, me.libelle(socle::mois::Graphie::Accentuee), numero_parti)))?;
                (ps, j, me)
            }
            None => (paies, i, mois_paie),
        };
        let effet = engagement::etats::effet_de_l_avenant(ctx, compagnie, siens, Some(depuis))?;
        let p = &paies[i];
        let ent = documents::avenant::ent_du_mois(ctx, mois_parti);
        // Le modele avec lequel le contrat est parti : l'avenant cite ses articles.
        let modele = crate::modeles_contrat::du_contrat_parti(ctx, parti.modele.as_ref(), p)?.lu.decoupe("le modèle du contrat").map_err(|m| m.reclasser(Classe::Illisible))?;
        let numero_porte = p.engagement.numero.as_ref();
        let vals = documents::avenant::valeurs_de_la_paie(ctx, &ent, p, numero_porte)?;
        // L'ancien texte s'ecrit du modele avec les valeurs de la version partie, au mois compare (ou, pour un contrat sans
        // terme dont cette version n'avait pas encore ecrit ce mois, a son dernier mois d'avant : ses termes s'y reconduisent).
        // Ce que le contrat parti a dit est ecrit : la validation de la version sur laquelle il est parti a ecrit la page de
        // chacun de ses chapitres, et la version passee les garde (`engagement::paies::de_la_version`). Rien ne s'y recalcule.
        // Une version de l'ancienne forme, qui n'ecrivait ses pages que jusqu'au present, n'a pas toujours ecrit celle du
        // mois compare (un contrat parti avant son premier mois) : l'avenant cite alors les termes que sa saisie ecrite dit
        // (`stock::Validation::saisie`), en clair, sans rien calculer (`engagement::versions::termes_changes`).
        let o = siens.objet();
        let mut mois = engagement::paies::mois_ecrits(&ctx.racine, o)?;
        mois.retain(|m| *m <= mois_compare);
        let mut trouvee = None;
        for m in mois.iter().rev() {
            if let Some(p) = engagement::etats::paie_ecrite_relue(ctx, compagnie, o, passee, *m)? {
                trouvee = Some(p);
                break;
            }
        }
        let modifications = match trouvee {
            Some(ancienne) => {
                let ent_parti = documents::avenant::ent_du_contrat_parti(ctx, &parti_le, mois_parti);
                let avant = documents::avenant::valeurs_de_la_paie(ctx, &ent_parti, &ancienne, numero_porte)?;
                documents::avenant::modifications(&modele, &avant, &vals)?
                    .into_iter()
                    .map(|x| ArticleModifie { numero: Some(x.numero), article: x.article, avant: x.avant, apres: x.apres, blocs: x.blocs, phrase: None, jour: None })
                    .collect()
            }
            None => {
                let sans_saisie = || erreur(Classe::Illisible, format!("La version validée du contrat {} ne garde pas sa saisie : l'avenant ne se compare pas.", numero_parti));
                let convenue = passee.saisie().ok_or_else(sans_saisie)?;
                let presente = o.brut.valide.as_ref().and_then(|x| x.saisie.as_ref()).ok_or_else(sans_saisie)?;
                let changes = engagement::versions::termes_changes(convenue, presente);
                documents::avenant::changements_en_clair(ctx, &*p.engagement.nat()?, &changes)?
                    .into_iter()
                    .map(|m| ArticleModifie { numero: None, article: m.article, avant: m.avant, apres: m.apres, blocs: Vec::new(), phrase: Some(m.phrase), jour: Some(m.jour) })
                    .collect()
            }
        };
        let paie = paies.into_iter().nth(i).ok_or_else(|| aucun_contrat(salarie, debut, mois_parti))?;
        Ok(ComparaisonDuContrat { paie, effet, modifications })
    }
}

/// Refus : le contrat parti n'a plus son engagement, ou plus sa paie.
fn aucun_contrat(salarie: &droit::contexte::IdSalarie, debut: &Jour, mois: Mois) -> socle::echec::Echec {
    erreur(Classe::Refuse, format!("Aucun contrat de {} commençant le {} dans les engagements de {}.", salarie, debut.jj_mm_aaaa(), mois))
}

/// L'AVENANT D'UN CONTRAT PARTI D'ICI ET SIGNE : ce qu'il modifierait, article par article, compare au dernier papier
/// signe tel qu'il est parti (le contrat, ou son dernier avenant signe, `engagement::etats::EtatDesPapiers::signe`,
/// `version_du_papier`). `None` : aucun contrat de ce
/// numero n'est parti. Refus : rien n'est signe (un contrat pas signe ne se modifie pas, il se refait : code civil,
/// art. 1193).
fn avenant_d_un_contrat_parti(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeAvenant) -> R<Option<AvenantLu>> {
    let salarie = &c.salarie;
    let Some(numero_voulu) = c.numero() else { return Ok(None) };
    let Some(lu) = ContratPartiLu::de(ctx, salarie, c.debut, numero_voulu)? else { return Ok(None) };
    let (parti, departs, numero_parti) = (&lu.parti, &lu.departs, &lu.numero);
    let papiers = engagement::etats::etat_des_papiers(ctx, compagnie, &lu.siens, departs)?;
    // Ce que le papier signe a dit : la version sur laquelle il est parti, jamais une version enregistree depuis sans
    // envoi (`engagement::etats::version_du_papier`).
    let depuis = match papiers.signe.as_ref() {
        Some(d) => engagement::etats::version_dite(&lu.siens, d).ok_or_else(|| engagement::etats::papier_sans_version(&lu.siens))?,
        None => {
            return Err(refus(format!(
                "Le contrat n° {} n'est pas signé : il ne se modifie pas par un avenant, il se refait (« Envoyer à la signature… »). Rien n'est écrit.",
                numero_parti
            )))
        }
    };
    let ComparaisonDuContrat { paie, effet, modifications } = lu.comparer(ctx, compagnie, depuis)?;
    let p = &paie;
    let mut m = Moteur::nouveau(ctx, compagnie);
    let g = m.globales()?;
    let deja = envois::etats::avenants_du_contrat(g.avenants.get(&(p.salarie.id.clone(), parti.numero.clone())), parti);
    let numero = papiers.avenant_suivant;
    let partis = departs.papiers(salarie, numero_parti);
    let date_contrat = engagement::etats::date_du_contrat(partis)
        .ok_or_else(|| refus(format!("Le contrat n° {} de {} n'est pas parti : il n'a pas d'avenant.", numero_parti, ctx.nomme(salarie))))?;
    let nomme = ContratNomme::de(p)?;
    Ok(Some(AvenantLu {
        salarie: c.salarie.clone(),
        bornes: p.engagement.contrat(),
        nom: crate::nom_a_l_ecran(&p.salarie, salarie),
        spectacle: nomme.spectacle,
        periode: nomme.periode,
        mois: parti.mois,
        contrat: parti.numero.clone(),
        date_contrat,
        signe: papiers.contrat_signe.as_ref().and_then(|s| s.signe),
        contrat_signe: None,
        numero,
        effet,
        modifications,
        remplace: avenant_remplace(&papiers),
        avenants: avenants_dits(deja, partis, &papiers),
        // Sans boite courriel, l'avenant s'imprime avec les contrats (`contrats-imprimer`) : rien ne part d'ici.
        boite_liee: crate::ouverture::boite_liee(ctx)?,
        destinataire: p.salarie.email.dite().cloned(),
    }))
}

/// L'AVENANT D'UN CONTRAT SIGNE HORS DU LOGICIEL (`engagement::signe_ailleurs`) : le contrat n'est pas parti d'ici, le
/// logiciel ne connait pas son texte. Ce qu'il disait est ce que disait l'engagement sur la version de son dernier avenant
/// parti, ou, sans avenant, son premier mois ; ce qui change, chaque terme date depuis (`engagement::versions::termes_changes`),
/// se dit en clair, sans article (`documents::avenant::changements_en_clair`). `None` : ce n'est pas un contrat signe
/// ailleurs (le contrat du mois de la charge, ou du mois present, qui porte ce numero).
fn avenant_d_un_contrat_signe_ailleurs(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeAvenant) -> R<Option<AvenantLu>> {
    let salarie = &c.salarie;
    let Some(numero) = c.numero() else { return Ok(None) };
    // Le mois de l'ecran ; la ligne de commande qui ne le dit pas lit le mois present.
    let mois = match c.mois {
        Some(m) => m,
        None => ctx.aujourdhui.mois_civil(),
    };
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (_data, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois, None, &departs)?;
    let Some(i) = etats::paie_du_contrat(&paies, salarie, numero)? else { return Ok(None) };
    let p = &paies[i];
    if !engagement::signe_ailleurs(&ctx.lu, &p.engagement)? {
        return Ok(None);
    }
    let debut = p.engagement.contrat().debut();
    let Some(v) = engagement::etats::valide_du_contrat(ctx, salarie, numero)? else { return Ok(None) };
    // Une version qui ne garde pas sa saisie ne se compare pas : l'avenant se refuse.
    let saisie_de = |s: Option<&engagement::stock::Saisie>| {
        s.cloned().ok_or_else(|| erreur(Classe::Illisible, format!("La version validée du contrat {} ne garde pas sa saisie : l'avenant ne se compare pas.", numero)))
    };
    let presente = saisie_de(v.objet().brut.valide.as_ref().and_then(|x| x.saisie.as_ref()))?;
    // Ce que disait le dernier avenant signe, tel qu'il est parti ; aucun : le contrat signe hors du logiciel, que dit le
    // premier mois (ses termes dates depuis sont les avenants).
    let papiers = engagement::etats::etat_des_papiers(ctx, compagnie, &v, &departs)?;
    let convenue = match papiers.signe.as_ref() {
        Some(d) => saisie_de(engagement::etats::version_du_papier(&v, engagement::etats::version_dite(&v, d).ok_or_else(|| engagement::etats::papier_sans_version(&v))?)?.saisie())?,
        None => engagement::stock::Saisie { avenants: Vec::new(), ..presente.clone() },
    };
    let nat = p.engagement.nat()?;
    let changes = engagement::versions::termes_changes(&convenue, &presente);
    let modifications = documents::avenant::changements_en_clair(ctx, &nat, &changes)
        ?
        .into_iter()
        .map(|m| ArticleModifie { numero: None, article: m.article, avant: m.avant, apres: m.apres, blocs: Vec::new(), phrase: Some(m.phrase), jour: Some(m.jour) })
        .collect::<Vec<_>>();
    let version_signee = papiers.signe.as_ref().and_then(|d| engagement::etats::version_dite(&v, d));
    let effet = engagement::etats::effet_de_l_avenant(ctx, compagnie, &v, version_signee)?;
    let g = Moteur::nouveau(ctx, compagnie).globales()?;
    let deja: Vec<AvenantParti> = g.avenants.get(&(p.salarie.id.clone(), p.engagement.numero.clone())).into_iter().flatten().cloned().collect();
    let numero_avenant = papiers.avenant_suivant;
    let nomme = ContratNomme::de(p)?;
    Ok(Some(AvenantLu {
        salarie: c.salarie.clone(),
        bornes: p.engagement.contrat(),
        nom: crate::nom_a_l_ecran(&p.salarie, salarie),
        spectacle: nomme.spectacle,
        periode: nomme.periode,
        mois,
        contrat: Some(numero.clone()),
        date_contrat: debut,
        signe: None,
        contrat_signe: Some(crate::gestes::signature::contrat_signe_dit(ctx, salarie, debut)?),
        numero: numero_avenant,
        effet,
        modifications,
        remplace: avenant_remplace(&papiers),
        avenants: avenants_dits(deja, departs.papiers(salarie, numero), &papiers),
        boite_liee: crate::ouverture::boite_liee(ctx)?,
        destinataire: p.salarie.email.dite().cloned(),
    }))
}

// ------------------------------------------------------------------ pieces-parties

/// Le fichier d'une piece partie est-il dans les sorties du mois ou leur envoi ? Un NOM, jamais un chemin.
fn piece_existe(racine: &Path, mois: Mois, fichier: &NomDeFichier) -> R<bool> {
    Ok(documents::sorties_du_mois::SortiesDuMois::du_mois(racine, mois)?.chercher(fichier)?.is_some())
}

fn piece(racine: &Path, quoi: String, quand: InstantOuJour, mois: Option<Mois>, fichier: &NomDeFichier) -> R<PiecePartie> {
    // Une piece sans mois n'est rangee dans aucun dossier de mois.
    let existe = match mois {
        Some(m) => piece_existe(racine, m, fichier)?,
        None => false,
    };
    let ouvrir = match mois {
        Some(mois) if existe => {
            let charge = crate::documents::ChargePiecePartie { mois, fichier: fichier.clone() };
            Some(crate::etapes::action(Route::PiecePartie, charge, None, "Ouvrir".into()))
        }
        _ => None,
    };
    let absente = match ouvrir {
        Some(_) => None,
        None => Some(crate::ouverture::aide("piece_absente")?),
    };
    Ok(PiecePartie { quoi, quand, quand_dit: quand.dit(), declare: Vec::new(), ouvrir, absente })
}

/// CE QUE LA DPAE PARTIE `fichier` (rangee sous `mois`) A DECLARE POUR L'EMBAUCHE `x`, en clair : le fichier relu
/// (`dpae::relire`), l'enregistrement dont l'identite declaree est celle de la fiche du salarie
/// (`depots::declare_la_fiche`) et l'embauche son premier jour. L'embauche et son contrat,
/// son NIR ou son absence. Un fichier absent ne dit rien ici (la piece le dit) ; un fichier qui ne se relit pas, ou qui
/// ne declare pas ce salarie, le dit : rien ne se refuse.
fn dpae_en_clair(ctx: &Contexte, mois: Option<Mois>, fichier: &NomDeFichier, x: &journal::EmbaucheDeclaree) -> R<Vec<String>> {
    let Some(mois) = mois else { return Ok(Vec::new()) };
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?;
    let Some(d) = sorties.chercher(fichier)? else { return Ok(Vec::new()) };
    let Some(octets) = sorties.octets(d, fichier)? else { return Ok(Vec::new()) };
    let relus = match declarations::dpae::relire(&socle::texte::texte_latin1(&octets)) {
        Ok(r) => r,
        Err(e) => return Ok(vec![format!("Le fichier parti ne se relit pas : {}", e.phrase)]),
    };
    let fiche = ctx.salaries.get(&x.salarie);
    let debut = x.contrat.debut();
    let Some(e) = relus.iter().find(|e| e.date_embauche == Some(debut) && fiche.is_some_and(|f| crate::depots::declare_la_fiche(&e.identite, &f.champs))) else {
        return Ok(vec![format!("Aucune embauche du fichier parti au {} ne porte l'identité que la fiche de {} dit aujourd'hui.", debut.jj_mm_aaaa(), ctx.nomme(&x.salarie))])
    };
    // L'heure du depot, le rang la dit deja (le journal) : celle ou le fichier s'est ecrit ne s'y ajoute pas.
    let mut dit: Vec<String> = Vec::new();
    let contrat = match (e.type_contrat, e.date_fin) {
        (Some(t), Some(fin)) => format!(", {} jusqu'au {}", t.libelle(), fin.jj_mm_aaaa()),
        (Some(t), None) => format!(", {}", t.libelle()),
        (None, _) => String::new(),
    };
    dit.push(format!("Embauche le {}{}", debut.jj_mm_aaaa(), contrat));
    dit.push(match &e.identite.nir {
        Some(nir) => format!("NIR {}", nir),
        None => "Sans NIR (demande d'immatriculation)".to_string(),
    });
    Ok(dit)
}

/// Le titre de la boite quand le mois ne montre pas l'engagement, ou qu'il manque de quoi calculer son etat.
const PIECES_PARTIES: &str = "Pièces parties";

/// `pieces-parties` : les FICHIERS partis pour le contrat n° `numero` -- la DPAE deposee, le contrat envoye a la
/// signature, le contrat revenu signe et la preuve de la signature. Lu au journal ; rien ne part. La phrase dit chaque
/// piece et son jour, comme la boite de l'ecran.
fn pieces_parties(ctx: &Contexte, c: ChargePieces) -> R<PiecesParties> {
    let numero = c.numero.ok_or_else(|| {
        erreur(Classe::Manque, "Quel contrat ? Donnez son numéro (« numero »), tel que signature-apercu le rend. Rien n'est écrit.")
    })?;
    let le_salarie = c.salarie;
    let mut qui: Option<IdSalarie> = le_salarie.clone();
    let racine = ctx.racine.as_path();
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;

    // La ligne d'un contrat (une embauche d'une DPAE, un contrat parti, un contrat revenu) est-elle celle du contrat n°
    // `numero` (de ce salarie, quand il est dit) ?
    let ce_contrat = |s: &IdSalarie, n: Option<&NumeroContrat>| n == Some(&numero) && le_salarie.as_ref().is_none_or(|x| x == s);
    let mut dpae = Vec::new();
    for e in journal::filtrer(&lignes, Some(documents::Acte::Dpae), None, Some(socle::mode::Mode::Reel)).filter_map(journal::Ligne::dpae) {
        let Some(fichier) = e.fichier.as_ref() else { continue };
        if !e.accepte {
            continue;
        }
        if let Some(x) = e.detail.embauches.iter().find(|x| ce_contrat(&x.salarie, x.numero.as_ref())) {
            qui.get_or_insert_with(|| x.salarie.clone());
            // Ce qu'elle a declare ne se relit que dans la boite de la DPAE.
            let declare = if c.acte == crate::etapes::ActeDuCarre::Dpae { dpae_en_clair(ctx, e.mois, fichier, x)? } else { Vec::new() };
            dpae.push(PiecePartie { declare, ..piece(racine, "DPAE déposée".into(), e.quand(), e.mois, fichier)? });
        }
    }

    let mut contrat: Vec<PiecePartie> = Vec::new();
    // Ce qui a servi le salarie est parti (`etats::papier_parti`) : la ligne acceptee, ou le courriel coupe en route qui
    // a atteint son adresse.
    for l in lignes.iter() {
        let Some(e) = l.signature() else { continue };
        let parti = etats::mot_de_la_remise(Some(e.detail.remise), etats::PlaceDeLaRemise::Recit);
        for x in e.detail.contrats.iter().filter(|x| ce_contrat(&x.salarie, x.numero.as_ref()) && etats::papier_parti(e, x)) {
            qui.get_or_insert_with(|| x.salarie.clone());
            let quoi = match (x.piece(), x.acte) {
                (journal::PieceDuContrat::Avenant(a), _) => format!("{} {}", socle::texte::majuscule(&avenant_dit(Some(a))), parti),
                (journal::PieceDuContrat::AvenantSansNumero, _) => format!("{} {}", socle::texte::majuscule(&avenant_dit(None)), parti),
                (journal::PieceDuContrat::Contrat, Some(journal::ActeDuContrat::Remplace)) => format!("Contrat qui annule et remplace le {}, {}", contrat_dit(x.remplace.as_ref()), parti),
                (journal::PieceDuContrat::Contrat, _) => format!("Contrat {}", parti),
            };
            contrat.push(piece(racine, quoi, e.quand(), Some(x.mois), &x.fichier)?);
        }
        // CE QUI EN EST REVENU, sur la ligne de chaque envoi.
        for d in e.retours.iter().filter(|d| ce_contrat(&d.salarie, d.numero.as_ref())) {
            if let Some(f) = d.fichier_signe.as_ref() {
                let quoi = match d.avenant {
                    Some(a) if d.acte == Some(journal::ActeDuContrat::Avenant) => format!("Avenant n° {} signé, contresigné", a),
                    _ => "Contrat signé, contresigné".to_string(),
                };
                contrat.push(piece(racine, quoi, d.quand.into(), l.mois(), f)?);
            }
            if let Some(p) = d.preuve.as_deref().filter(|p| !p.is_empty()) {
                contrat.push(piece(racine, "Réponse « Je signe » du salarié (preuve)".into(), d.quand.into(), l.mois(), &NomDeFichier::lire(p)?)?);
            }
        }
    }
    contrat.sort_by(|a, b| a.quand.cmp(&b.quand));
    let de: String = qui.as_ref().map(|cle| format!(" de {}", ctx.nomme(cle))).into_iter().collect();
    // La DPAE garde ses capitales ; une piece du contrat se dit en minuscule initiale.
    let (pieces, dites): (Vec<PiecePartie>, Vec<String>) = match c.acte {
        crate::etapes::ActeDuCarre::Dpae => {
            let dites = dpae.iter().map(|p| format!("{} le {}", p.quoi, p.quand_dit)).collect();
            (dpae, dites)
        }
        crate::etapes::ActeDuCarre::Contrat => {
            let dites = contrat.iter().map(|p| format!("{} le {}", p.quoi[..1].to_lowercase() + &p.quoi[1..], p.quand_dit)).collect();
            (contrat, dites)
        }
    };
    let phrase = if dites.is_empty() { socle::phrase!("Contrat {}{} : rien n'est parti.", numero, de) } else { socle::phrase!("Contrat {}{} : {}.", numero, de, dites.join(" ; ")) };
    // Ce que le carre en dit : la ligne de cet engagement, comme l'ecran du mois la calcule (`ligne_d_un_engagement`), et rien
    // d'autre. S'il manque de quoi la calculer, ce qui manque se dit a la place de l'etat : les pieces parties se montrent
    // quand meme. Une panne n'est pas un manque : elle remonte.
    let compagnie = variables_de_la_compagnie(&ctx.lu);
    let mut ecran = crate::ecran::EcranRendu::vide();
    let titre = match Moteur::nouveau(ctx, &compagnie).ligne_d_un_engagement(c.mois, &numero, le_salarie.as_ref()) {
        Ok(ligne) => match ligne.and_then(|l| crate::etapes::boite_du_carre(&l, &crate::envois_en_fond::EnvoisDuMois::de(&ctx.racine, c.mois), c.acte)) {
            Some(b) => {
                let titre = b.titre.clone();
                let (encart, rang) = b.en_ecran(!pieces.is_empty());
                ecran.encarts.extend(encart);
                ecran.rangs.push(rang);
                titre
            }
            None => PIECES_PARTIES.to_string(),
        },
        Err(e) if e.dit_un_manque() => {
            ecran.rangs.push(RangDeLaBoite { etat: Some(e.phrase), ..crate::ecran::RangDeLEcran::dit(String::new(), Vec::new()) });
            PIECES_PARTIES.to_string()
        }
        Err(e) => return Err(e),
    };
    ecran.rangs.extend(pieces.into_iter().map(PiecePartie::en_rang));
    Ok(PiecesParties { phrase, boite: crate::ecran::EcranEnBoite { titre, fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran } })
}
