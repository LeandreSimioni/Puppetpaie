//! Les lectures que les ecrans partagent : `etat` (tout le JSON que la page lit en s'ouvrant -- la configuration
//! verifiee, l'historique des mois, les listes ou l'on choisit, les referentiels livres avec le logiciel), `configuration`,
//! `maj-etat` et `courriels-fictifs`.
//!
//! AUCUN CALCUL DE PAIE, et aucun secret lu : la boite courriel se dit par un
//! booleen (l'adresse posee et le secret present dans l'environnement ou le
//! coffre, jamais sa valeur), la compagnie fictive par son marqueur.

use droit::cases_des_fiches;
use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};


use crate::catalogue::{Acte, Affiche, Forme, Fiche, Refus, OPERATION};
use crate::catalogue::Route;
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::etapes::Moteur;
use compagnie::etat_dsn::Etat;
use declarations::champs;
use declarations::echeance_dsn::FenetreDeDepot;
use socle::ecran::{couleur_de_l_etat, EtatDEcran};
use droit::fiche::{CaseDeFiche, CaseEntreprise, CaseEtablissement, CaseSalarie, CaseSpectacle, FicheSaisie as _, MotEcrit, NomDeCase, NomDeFiche, ValeurDeCase};
use droit::autre_revenu_brut::AutreElementDeRevenuBrut;
use droit::catalogue::Rubrique;
use droit::contexte::{Contexte, IdSalarie};
use droit::natures::{self, MotifDeRupture};
use engagement::{self};
use socle::echec::{erreur, Classe, R};
use socle::fichiers::NomDeFichier;
use socle::mois::Mois;
use crate::catalogue::{Ecran, Place};
use crate::fiches::{anomalies_enregistrees, avec_les_illisibles, comblee, SorteDeFiche};
use crate::temps::TempsDeLaCase;

pub(crate) mod liste_des_fiches;

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Lecture;

/// CE QUE LA CARTE D'UN ENGAGEMENT DIT DE SES CASES (`aides` de la route `etat`) : l'aide de chaque case, qu'elle montre
/// au survol ou sous la case ; la page n'en ecrit aucune ; et les phrases que des routes rendent par leur cle (`aide`).
/// Les articles cites sont ceux du code du travail, sauf mention.
const AIDES: &[(&str, &str)] = &[
    ("heures_par_mois", "La durée du travail du contrat, en heures par mois (S21.G00.40.013)."),
    ("net", "Ce que le salarié touche sur son compte."),
    ("cout", "Le brut et les cotisations patronales : ce que l'employeur sort."),
    ("viser", "Écrire dans une case : les taux se recalculent pour y tomber."),
    ("metier", "Le métier de ce contrat ; une carte neuve prend celui du dernier contrat du salarié."),
    ("niveau", "Le niveau de ce métier dans la grille de la convention : la DSN en déclare le cadre et le classement ; la prime d'ancienneté et le minimum de l'aide en dépendent."),
    ("recours", "Pourquoi ce CDD est conclu : la DSN le déclare (motif de recours)."),
    ("annee_d_apprentissage", "L'année de sa formation au premier jour du contrat ; elle avance seule chaque année. Pour une licence professionnelle préparée en un an, la 2e (D. 6222-32)."),
    ("fin_d_apprentissage", "Pour un CDI qui commence par un apprentissage (L. 6222-7) : son dernier jour. Jusque-là il est payé en apprenti, ensuite comme tout CDI. Le contrat est le Cerfa FA13, à envoyer à votre Opco."),
    ("fin_de_professionnalisation", "Pour un CDI qui commence par une professionnalisation (L. 6325-11) : son dernier jour. Le contrat est un Cerfa, à envoyer à votre Opco."),
    ("gratification_horaire", "Obligatoire au-delà de deux mois de stage (L. 124-6 du code de l'éducation), et alors au moins 15 % du plafond horaire de la Sécurité sociale. Jusque-là elle ne cotise pas ; ce qui dépasse cotise."),
    ("heures_de_presence", "Les heures où le stagiaire a été présent ce mois. Vide : ses jours travaillés, 7 heures par jour."),
    ("bac_pro", "Son salaire minimum en dépend jusqu'à 26 ans (D. 6325-15) : 55 % du Smic avant 21 ans, 70 % ensuite ; 65 % et 80 % s'il a un bac pro, ou plus."),
    ("diplome_prepare", "Le niveau du diplôme qu'il prépare : la DSN le déclare. Le contrat lui-même est le Cerfa FA13, à remplir et à envoyer à votre Opco."),
    ("periode_essai_jours", "La durée de la période d'essai que le contrat prévoit ; vide : aucune."),
    ("personne_remplacee", "Le contrat d'un remplacement nomme la personne remplacée et sa qualification (L. 1242-12, 1°)."),
    ("repartition_horaire", "À temps partiel, le contrat dit la répartition des heures entre les jours de la semaine ou les semaines du mois (L. 3123-6) : par exemple, lundi, mardi et jeudi, de 9 h à 17 h."),
    ("clauses_particulieres", "Les clauses propres à ce contrat : le paragraphe « Clauses particulières » du modèle les imprime ; vide : il se tait."),
    ("modele_contrat", concat!("Le modèle que suit le contrat de cet engagement ; vide : le modèle par défaut de sa nature (", droit::page!(ModelesContrat), ").")),
    ("engagement_licenciement", "La convocation à l'entretien préalable (L1232-2 ; L1332-2 pour une faute)."),
    ("signature_convention", "La date de signature de la convention de rupture (L1237-13)."),
    ("dernier_paye", "Le dernier jour payé au salaire habituel : la fin du contrat, sauf préavis non effectué."),
    ("en_droit_a_la_retraite", "CGI, art. 80 duodecies, 6° : l'indemnité n'est imposable que si le salarié est en droit de bénéficier d'une pension de retraite d'un régime obligatoire."),
    ("preavis_non_effectue", "L1234-5 : le préavis dont l'employeur dispense le salarié est payé en indemnité compensatrice."),
    ("preavis_mois", "La durée du préavis, en mois ; vide : celle de la loi et de la convention."),
    ("salaire_reconstitue", "L1226-16 : le salaire mensuel qu'il aurait reçu s'il avait continué à travailler à son poste, primes comprises. Vide, c'est le salaire du contrat : ajoutez-y ses primes."),
    ("conge_parental_partiel", "Le premier jour du congé parental à temps partiel en cours au licenciement, pour un salarié engagé à temps plein : l'indemnité se calcule sur son salaire à temps complet (CJUE, 8 mai 2019, C-486/18)."),
    ("precarite_due", "L1243-10 : deux cas ne se lisent pas dans le contrat, l'étudiant pendant ses vacances et le salarié qui refuse un CDI ; dire lequel."),
    ("date_paiement", "Le jour du virement de ce contrat, s'il diffère de celui de la configuration."),
    ("lieu", "Le lieu que le contrat imprime quand une ligne de paie n'en dit pas."),
    ("jours", "Les jours travaillés que la DSN déclare : ceux que les jours cochés disent, pour un CDDU."),
    ("quotite_reference", "La durée de référence de l'entreprise pour ce contrat (S21.G00.40.012)."),
    ("indemnite_licenciement", "Le montant retenu, entre l'indemnité légale et la conventionnelle."),
    ("faute_grave", "Une fin de période d'essai pour faute grave : pas d'indemnité du délai de prévenance (L1221-25)."),
    ("bornes_au_mois", "Un contrat payé au mois n'a pas de jour coché : ses bornes se disent ici. La date de fin d'un CDD est celle qui déclenche le signalement de fin de contrat (nature 07) : son délai et sa date butoir se lisent sous « Fin de contrat »."),
    ("bornes_au_calendrier", "Le contrat va du premier au dernier jour coché, planning compris, quand on a coché des jours dans les mois suivants depuis le calendrier d'une ligne. Ses cachets suivants se paient dans le mois suivant (le mois venu, le contrat y est repris, ses jours cochés) ; la DPAE et le contrat imprimé ne partent qu'avec ce mois-ci, le certificat Congés Spectacles à la fin du contrat."),
    ("numero", "Le numéro sous lequel votre ancien logiciel a déjà déclaré ce contrat en DSN ; vide : le logiciel en donne un."),
    ("debut_au_mois", "Sa date de début, celle du contrat signé."),
    ("bornes_jouees", "Du premier au dernier jour joué."),
    ("plusieurs_mois", "Les cachets des mois suivants se paieront dans le fichier de leur mois (« reprendre un contrat en cours » les retrouvera cochés) ; ce mois-ci partent le contrat et la DPAE pour le contrat entier."),
    ("a_dire_avant_signaler", "À dire dans sa carte, sous « Contrat », avant de signaler :"),
    ("jours_deja_indemnises", "Les jours d'arrêt déjà indemnisés dans les douze mois : ils réduisent la durée du maintien."),
    ("indemnites_journalieres", "Le montant d'un jour, tel que l'écrit le relevé de la CPAM ou son bordereau de paiement : brut, avant CSG et CRDS, puis net. Le maintien de salaire s'en déduit."),
    ("signalement_dsn", "Le logiciel écrit le fichier du signalement ; le dépôt, sur net-entreprises, est l'étape suivante. La DSN du mois le répétera : l'une ne remplace pas l'autre."),
    ("deja_signale", "Un nouveau signalement ne remplace rien : pour corriger ce qui est parti, un annule-et-remplace vise l'identifiant rendu par le point de dépôt (sur le certificat de conformité)."),
    ("signalement_fin", "Il va à France Travail, qui en tire l'attestation employeur : c'est elle qui ouvre les droits du salarié. La DSN du mois ne le remplace pas."),
    ("identifiant_remplace", "JJMMAAAA suivi du rang de l'envoi, lu sur son certificat de conformité ; vide pour un signalement normal."),
    ("reference_faite", "L'accusé de réception, le numéro du recommandé, s'il y en a un."),
    ("hors_dsn", "Elle ne part pas avec la DSN."),
    ("prolongation", "La nouvelle fin prescrite, celle de l'avis de prolongation."),
    ("cloture", "Les saisies et les sorties de l'année ne se modifieront plus (rouvrir reste possible, depuis l'Historique). Tout ce qu'il faut garder (saisies, bulletins, contrats signés, DPAE, DSN, certificats, retours des organismes, journal des dépôts, fiches, export compta) est réuni dans l'archive de l'exercice."),
    ("cloture_refus", "La clôture vient après la dernière DSN de l'année : elle est refusée si un mois avec des paies n'a pas de DSN acceptée au journal."),
    ("cloture_forcer", "Si une DSN manque au journal (déposée ailleurs, par exemple), cochez « Clore malgré tout »."),
    ("importes", "Engagements de l'ancien logiciel : rien ne se calcule ici."),
    ("apercu_vide", "Ajouter un engagement, une ligne de paie et ses jours joués."),
    ("apercu_vide_permanents", "Ajouter un engagement, une ligne de paie et ses jours joués, ou, pour un permanent, son salaire mensuel."),
    ("net_attend", "Le net s'affiche dès que l'engagement est complet."),
    ("qui_d_abord", "Choisir d'abord qui est payé."),
    ("lieu_jours", "Le lieu et les jours se posent sur chaque ligne de paie."),
    ("piece_absente", "N'est plus dans le dossier du mois."),
    ("dpae_cochees", "Cochées d'avance : les embauches dont la DPAE peut partir (huit jours avant, au plus tôt), ou a été refusée. Une DPAE déjà passée ne se redéclare pas : l'Urssaf recevrait deux déclarations pour un seul contrat."),
    ("dpae_heure", "Heure d'embauche déclarée : 08h00. Toutes les embauches cochées partent ensemble, dans un seul dépôt. D'abord le test, qui ne déclare rien ; puis, une fois le test revenu conforme, l'envoi réel."),
    ("import_natures", "Un bulletin de paie ne dit pas si le contrat est un CDI ou un CDD ; la DSN déposée du même mois pourrait le dire. Sinon, dites-le pour chacun : la DSN et les documents de fin de contrat en dépendent."),
    ("import_numero", "Le numéro du contrat : la rubrique S21.G00.40.009 de sa dernière DSN."),
    ("import_quotite", "La durée du travail, en heures par mois : la rubrique S21.G00.40.013 de la DSN."),
    ("import_ecarts", "Ce qui diffère entre la DSN et le bulletin d'un même mois."),
    ("import_copies", "Les fichiers lus sont copiés dans l'historique de la compagnie ; gardez-les aussi dans le dossier d'import : une version suivante du logiciel pourra en lire davantage."),
    ("import_rien", "Rien à reprendre : tout est déjà là."),
    ("import_avant_clic", "Rien n'est écrit avant ce clic."),
];

/// LES MOTS COMMUNS DE LA PAGE (ses boutons, ses tiroirs, ses boites : « Annuler », « Avancé », « Compris ») : la fenetre les
/// pose dans chaque page avec sa cale (`moteur::interface`, `MOTS`), l'accueil compris, avant qu'aucune compagnie ne
/// s'ouvre ; la page n'en ecrit aucun (`motDe`, `js/montrer.js`).
/// Ce que dit une case qu'un changement vide : la boîte qui date le changement d'une fiche le montre.
pub(crate) const VALEUR_EFFACEE: &str = "effacé";

const MOTS_DE_LA_PAGE: &[(&str, &str)] = &[
    ("historique_titre", "Historique des valeurs"),
    ("historique_fiche", "Toutes les valeurs de chaque case, passées et à venir, avec leurs dates et d'où elles viennent ; en gras, celle d'aujourd'hui. Celles d'avant restent pour les déclarations déjà envoyées."),
    ("non_enregistres", "Vos changements ne sont pas encore enregistrés."),
    ("non_enregistres_titre", "Changements non enregistrés"),
    ("garder_changements", "Enregistrer les changements"),
    ("jeter_changements", "Annuler les changements"),
    ("taille_du_texte", "Taille du texte"),
    ("taille_dit", "Taille de tout l'écran, sur ce poste"),
    ("rester", "Rester"),
    ("revenir_a", "Revenir à"),
    ("revenir", "Revenir"),
    ("fermer", "Fermer"),
    ("enregistrer_et_revenir", "Enregistrer et revenir"),
    ("rester_ici", "Rester ici"),
    ("a_remplir_ici", "À remplir :"),
    ("a_revoir", "À revoir"),
    ("enregistre", "Enregistré"),
    ("fiche_annuler", "Annuler"),
    ("compris", "Compris"),
    ("avance", "Avancé"),
    ("a_remplir", "À remplir."),
    ("choisir", "Choisir…"),
    ("non_enregistre", "Non enregistré :"),
    ("en_savoir_plus", "en savoir plus"),
    ("voir_la_suite", "Voir la suite"),
    ("ses_cases", "Ses cases"),
    ("copier_la_ligne", "Copier la ligne"),
    ("coller_la_ligne", "Coller la ligne"),
    ("poignee_dit", "Glisser pour copier la ligne dans une autre carte, ou la déplacer ; ou Ctrl+C, puis Ctrl+V dans l'autre carte"),
    ("mois_avant", "Mois d'avant"),
    ("mois_apres", "Mois d'après"),
    ("annee_avant", "Année d'avant"),
    ("annee_apres", "Année d'après"),
    ("copie_ailleurs", "Elle ne s'ouvre pas ici : l'écran a quitté le mois de l'engagement. Revenez-y et copiez de nouveau."),
    ("compagnie_fictive", "Compagnie fictive"),
    ("courriel_de", "De"),
    ("courriel_a", "À"),
    ("courriel_objet", "Objet"),
    ("courriel_piece", "Pièce jointe"),
    ("courriel_ouvrir_piece", "L'ouvrir ici"),
    ("courriel_corps", "Le courriel"),
    ("courriel_revenir", "← revenir au courriel"),
    ("ouvrir_le_pdf", "ouvrir le PDF"),
    ("pdf_pas_affiche", "Ce PDF ne s'affiche pas : il est peut-être abîmé, ou protégé par un mot de passe."),
    ("etape_suivante", "Étape suivante"),
    ("fiche_enregistrer", "Enregistrer"),
    ("fiche_modifiee", "modifications non enregistrées"),
    ("dater_titre", "Ce qui change"),
    ("dater_depuis", "À partir du"),
    ("dater_note", "ajouter une note"),
    ("dater_motif", "motif"),
    ("tout_cocher", "Tout"),
    ("valeur_vide", "vide"),
    ("valeur_effacee", VALEUR_EFFACEE),
    ("refus_titre", "Enregistrement refusé"),
    ("refus_corriger", "Corriger"),
    ("refus_forcer", "Enregistrer quand même"),
    ("dater", "Ce que vous changez vaut à partir d'une date : la voici proposée, changez-la si besoin, puis enregistrez."),
    ("dater_avant", "Avant cette date, la fiche garde ce qu'elle disait."),
    ("rien_enregistre", "Rien n'est enregistré : ce que vous avez saisi reste à l'écran, à enregistrer quand vous voulez."),
];

/// Les mots communs de la page, chacun sous sa cle (`MOTS_DE_LA_PAGE`).
pub fn mots_de_la_page() -> std::collections::BTreeMap<&'static str, &'static str> {
    MOTS_DE_LA_PAGE.iter().copied().collect()
}

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Etat,
        geste: "Dire ce que la page montre en s'ouvrant : le bandeau, l'auteur.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "bandeau (compagnie : son nom, ou null tant que sa fiche ne le dit pas ; rien d'autre : une erreur ou une valeur à saisir de nouveau se dit sur sa case et dans la pastille de sa fiche), auteur (phrase, nom, adresse) ; ce qui dessine une carte ouverte se lit quand elle s'ouvre (trousse-des-cartes)",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::Historique,
        geste: "Dire les mois de la compagnie, chacun son bilan.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "historique (les mois, chacun son titre, sa pastille, ses phrases, saisi_dit, son dépôt (depose_le, depose_dit), ses documents (documents_dit, sortes, fichiers), son exercice clos (clos, clos_dit), son échéance (echeance, echeance_depot), s'il se corrige (corrigeable) et, tant qu'il n'est pas fini, le geste qui l'ouvre : reprendre, comme une action des étapes ; tant qu'une valeur d'une fiche attend d'être saisie de nouveau, ce qui est écrit se lit, et ce qui se calcule (l'échéance, corrigeable, reprendre) cède la place à attend, la phrase qui dit ce qu'il attend, et à redire, le geste qui ouvre la demande : dit, route valeurs-illisibles, charge), phrase (aucun mois, quand il n'y en a pas)",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::Configuration,
        geste: "Dire la compagnie, le compte de ses fiches et leurs erreurs.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase (la compagnie, le compte de ses fiches, ses erreurs), bandeau (comme la route etat le rend : compagnie) ; elle lit tout ce que la compagnie a écrit : la mise à jour la demande au programme neuf",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::SansEcran,
    },
    Fiche {
        route: Route::MajEtat,
        geste: "Dire la version du logiciel.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "la version installée et ce que la mise à jour en sait, phrase",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        // Aucun bouton : ce que le pied montre de la mise a jour, a l'accueil comme ici, est la route `maj-recherche`.
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::CourrielsFictifs,
        geste: "Dire les courriels joués d'une compagnie fictive.",
        charge: &crate::simulation_courriels::ChargeCourrielsFictifs::CHARGE,
        exemple: r#"{"apres":"20261201"}"#,
        rend: "les courriels joués (à qui, quoi, quand)",
        refus: &[Refus { classe: Classe::Refuse, corriger: "rien : seulement dans une compagnie fictive" }],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::PieceAvancee(Place::Bandeau),
    },
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::Etat => {
            let super::SansCharge {} = charge.lire()?;
            en_json(etat(ctx)?)
        }
        // La part « configuration » de l'etat, pour les routes qui la rendent apres un enregistrement.
        Route::Configuration => {
            let super::SansCharge {} = charge.lire()?;
            en_json(configuration_dite(ctx)?)
        }
        Route::Historique => {
            let super::SansCharge {} = charge.lire()?;
            let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
            let mut m = Moteur::nouveau(ctx, compagnie);
            let historique = historique(&mut m, ctx)?;
            let phrase = if historique.is_empty() { Phrase::fixe(AUCUN_MOIS) } else { socle::phrase!("{} mois.", historique.len()) };
            en_json(HistoriqueDeLaCompagnie { phrase, historique })
        }
        Route::MajEtat => {
            let super::SansCharge {} = charge.lire()?;
            en_json(version()?)
        }
        Route::CourrielsFictifs => en_json(courriels_fictifs(ctx, &charge.lire()?)?),
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

macro_rules! dites {
    ($($t:ty),*) => {
        $(impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        })*
    };
}
dites!(EtatDeLaPage, ConfigurationDite, Version, CourrielsFictifs, HistoriqueDeLaCompagnie);

/// Ce que rend la route `historique` : les mois de la compagnie, chacun son bilan.
#[derive(Debug, serde::Serialize)]
pub(crate) struct HistoriqueDeLaCompagnie {
    phrase: Phrase,
    historique: Vec<MoisDuBilan>,
}

/// CE QUE LE BANDEAU DE LA PAGE MONTRE de la configuration : le nom de la compagnie ouverte (`compagnie`, aucun tant que
/// sa fiche ne le dit pas : qui en gère plusieurs sait dans laquelle il valide), et rien d'autre. Le bandeau est sur
/// tous les écrans : ce qui manque ou ce qui est faux se dit sur la chose à qui il manque. Une erreur, sur sa case et
/// dans la pastille de sa fiche (`pastille_de_la_fiche`) ; une valeur qui ne se lit plus, sur sa case
/// (`redire::anomalies_de`), dans la pastille de sa fiche, et sous chaque refus qu'elle cause, avec le geste qui la
/// redemande (`redire::demande_du_refus`) ; ce qui manque pour payer, sur sa case, et « Pour démarrer » le nomme.
///
/// Bandeau de la page : ce que la page montre de la configuration en s'ouvrant : ses erreurs, ce qui manque pour payer,
/// les compteurs.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct BandeauDeLaPage {
    compagnie: Option<String>,
}

impl BandeauDeLaPage {
    fn de(c: &ConfigurationDeLaPage) -> BandeauDeLaPage {
        BandeauDeLaPage { compagnie: c.nom.clone() }
    }
}

// ------------------------------------------------------------ la configuration

/// LES TEMPS DE CHAQUE CASE DATEE de la fiche `brute` a `jour` (`droit::fiche::temps_au`), chaque valeur ecrite comme le
/// fichier l'ecrit (`ValeurDeCase`) ; une case qui n'a qu'une valeur n'en a pas. La page les met en page.
pub(crate) fn temps_de<F: SorteDeFiche>(brute: Option<&F>, jour: &socle::date::Jour) -> R<Vec<TempsDeLaCase<ValeurDeCase>>> {
    struct Toutes {
        listes: Vec<(CaseDeFiche, R<Vec<droit::fiche::Datee<ValeurDeCase>>>)>,
    }
    impl droit::fiche::VoirListe for Toutes {
        fn liste<T: socle::ecriture::EcritureDeCase>(&mut self, cle: CaseDeFiche, liste: &[droit::fiche::Datee<T>]) {
            let lue = liste.iter().map(|e| Ok(droit::fiche::Datee::dite(e.depuis, ValeurDeCase::de(&socle::ecriture::CaseEcrite(&e.valeur)), e.note.clone()))).collect();
            self.listes.push((cle, lue));
        }
    }
    // Une fiche absente n'a aucune case datee.
    let mut t = Toutes { listes: Vec::new() };
    if let Some(brute) = brute {
        brute.voir_listes(&mut t);
    }
    let mut out = Vec::new();
    for (champ, lue) in t.listes {
        // Les autres etablissements sont une liste : leurs temps se disent case par case, ligne par ligne
        // (`temps_des_etablissements`).
        if champ == CaseEntreprise::Etablissements.into() {
            continue;
        }
        if let Some(temps) = crate::temps::d_une_case(crate::temps::CaseDatee::Case(champ), &lue?, jour, |a, b| a == b)? {
            out.push(temps);
        }
    }
    Ok(out)
}

/// LES TEMPS DES CASES DE CHAQUE AUTRE ETABLISSEMENT a `jour`, rangees par NIC, sous la case `etablissements` : la case de
/// chacun se lit dans les versions datees de la liste (sa valeur a chaque version ou il figure, une fois tant qu'elle ne
/// change pas, avec la note de la version qui l'a changee). Son taux AT/MP a sa case a lui, que le « i » de la case dit (`atmp::info_des_etablissements`,
/// `atmp::case_d_un_etablissement`).
pub(crate) fn temps_des_etablissements(ctx: &Contexte, jour: &socle::date::Jour) -> R<Option<TempsDeLaCase<ValeurDeCase>>> {
    type Cases = Vec<(CaseDeFiche, Vec<droit::fiche::Datee<ValeurDeCase>>)>;
    let Some(liste) = ctx.entreprise_brute().etablissements.as_deref() else { return Ok(None) };
    let principal = ctx.entreprise.nic_principal();
    let declarees = <droit::fiche::Etablissement as droit::fiche::FormeDeCase>::cases();
    let mut par_nic: Vec<(droit::fiche::Nic, Cases)> = Vec::new();
    for version in droit::fiche::valeurs_datees(liste) {
        // Chaque etablissement de la liste, dans son ordre : le NIC se lit dans l'etablissement, ses cases ecrites a cote.
        for e in version.valeur.iter().flatten() {
            let Some(nic) = e.nic.dite().filter(|n| Some(*n) != principal).cloned() else { continue };
            if !par_nic.iter().any(|(n, _)| *n == nic) {
                par_nic.push((nic.clone(), Vec::new()));
            }
            let Some((_, cases)) = par_nic.iter_mut().find(|(n, _)| *n == nic) else { continue };
            let ecrites = ValeurDeCase::de(e).and_then(|v| v.cases()).into_iter().flatten().filter_map(|(k, v)| v.map(|v| (k, v))).collect::<Vec<_>>();
            for d in &declarees {
                let cle: CaseDeFiche = d.cle.into();
                if cle != CaseEtablissement::TauxAtmp.into() && ecrites.iter().any(|(k, _)| k == d.cle.nom()) && !cases.iter().any(|(k, _)| *k == cle) {
                    cases.push((cle, Vec::new()));
                }
            }
            for (cle, datees) in cases.iter_mut() {
                let valeur = ecrites.iter().find(|(k, _)| k == cle.nom()).map(|(_, v)| v.clone());
                if datees.last().is_some_and(|d| d.valeur == valeur) {
                    continue;
                }
                datees.push(droit::fiche::Datee::dite(version.depuis, valeur, version.note.clone()));
            }
        }
    }
    let mut lignes = Vec::new();
    for (nic, cases) in par_nic {
        // Il se nomme par son dernier libelle, sinon par son NIC.
        let libelle = cases.iter().find(|(k, _)| *k == CaseEtablissement::Libelle.into()).and_then(|(_, d)| d.last()).and_then(|d| d.valeur.as_ref()).and_then(|v| v.ecrite().mot().map(str::to_string));
        let dit = match libelle {
            Some(l) => l,
            None => nic.to_string(),
        };
        let mut temps = Vec::new();
        for (cle, datees) in cases {
            if let Some(t) = crate::temps::d_une_case(crate::temps::CaseDatee::Case(cle), &datees, jour, |a, b| a == b)? {
                temps.push(t);
            }
        }
        lignes.push(crate::temps::TempsDUneLigne { cle: nic, dit, cases: temps });
    }
    Ok(crate::temps::d_une_liste(CaseEntreprise::Etablissements.into(), lignes))
}

/// CE QUE LA LIGNE D'UNE FICHE DIT, dans la liste de sa sorte (`liste_des_fiches`) et en tete de la fiche : la fiche
/// COMBLEE (`montree` : une fiche d'avant ne porte que la forme declaree, et l'ecran doit proposer une forme lisible de
/// depart ; rien n'est ecrit pour autant), si elle est archivee ou a nommer, et ce qui l'identifie (`quoi_dit`) ; sa
/// pastille, quand elle se montre (`pastille_de_la_fiche`).
struct LigneDeLaFiche<P> {
    montree: P,
    /// La fiche telle qu'elle se verifie (`SorteDeFiche::retenue`) : sa pastille ne se juge que si sa ligne se montre.
    retenue: P,
    archivee: bool,
    sans_titre: bool,
    quoi_dit: String,
}

/// La ligne de la fiche `plate`.
fn ligne_de_la_fiche<F: SorteDeFiche>(plate: F::Plate) -> R<LigneDeLaFiche<F::Plate>> {
    let nom = F::NOM;
    let retenue = F::retenue(plate);
    let montree = comblee::<F>(&retenue)?;
    let archivee = montree.ecrite(CaseSalarie::Actif.into()) == MotEcrit::OuiNon(false);
    // Ce que la ligne de la fiche dit, dans la liste : ce qui l'identifie (le metier et le matricule d'un salarie, le
    // numero d'objet et le code analytique d'un spectacle).
    let lu = |k: NomDeCase| montree.ecrite(k.into()).mot().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    // Un spectacle dont l'import n'a lu que le numero d'objet porte le titre « A COMPLETER » : la page le range a part.
    let sans_titre = nom == NomDeFiche::Spectacle && a_nommer(lu(CaseSpectacle::Titre.into()).as_deref());
    let quoi = match nom {
        NomDeFiche::Salarie => [
            lu(CaseSalarie::EmploiAffichage.into()).or_else(|| lu(CaseSalarie::Emploi.into())),
            lu(CaseSalarie::CodeSalarie.into()).map(|m| format!("matricule {}", m)),
        ],
        _ => [lu(CaseSpectacle::NumeroObjet.into()), lu(CaseSpectacle::CodeAnalytique.into()).map(|a| format!("analytique {}", a))],
    };
    let quoi_dit = quoi.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    Ok(LigneDeLaFiche { montree, retenue, archivee, sans_titre, quoi_dit })
}

/// LA PASTILLE DE LA LIGNE `l`, quand elle se montre : archivee (une information), ses erreurs (a corriger, la compagnie
/// le peut), ce qui est a verifier, ou complete. La fiche se verifie telle qu'elle est ; sa forme lisible comblee
/// n'est qu'un depart pour l'ecran ; une valeur qui ne se lit plus y compte par sa seule anomalie
/// (`fiches::avec_les_illisibles`).
fn pastille_de_la_fiche<F: SorteDeFiche>(ctx: &Contexte, cle: &F::Cle, l: &LigneDeLaFiche<F::Plate>) -> R<socle::ecran::Pastille> {
    let nom = F::NOM;
    if l.archivee {
        return Ok(socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Information, "archivé"));
    }
    let anomalies = avec_les_illisibles::<F>(ctx, Some(cle), anomalies_enregistrees::<F>(&l.retenue)?);
    let grave = |a: &champs::Anomalie| a.gravite == champs::Gravite::Erreur;
    let erreurs = anomalies.iter().filter(|a| grave(a)).count();
    let a_verifier = anomalies.len() - erreurs;
    let pluriel = |n: usize| if n > 1 { "s" } else { "" };
    // Ce qui est a corriger ou a verifier se nomme : le libelle de sa case.
    let nommer = |erreur: bool| -> R<String> {
        let siennes: Vec<&champs::Anomalie> = anomalies.iter().filter(|a| grave(a) == erreur).collect();
        let mut cases: Vec<String> = Vec::new();
        for a in &siennes {
            let libelle = match cases_des_fiches::champ(nom, a.champ)?.map(|c| c.libelle).filter(|l| !l.is_empty()) {
                Some(l) => l,
                None => a.champ.to_string(),
            };
            let mut lettres = libelle.chars();
            let libelle: String = lettres.next().into_iter().flat_map(char::to_lowercase).chain(lettres).collect();
            if !cases.contains(&libelle) {
                cases.push(libelle);
            }
        }
        Ok(cases.join(", "))
    };
    // CE QU'UN ACTE EXIGERA ET QUI EST VIDE, la liste meme que « Pour demarrer » dit de la fiche
    // (`demarrage::manquants_de_la_fiche`) : une fiche ne se dit pas complete si le contrat ou la DSN la refuseront.
    let mut a_remplir: Vec<String> = Vec::new();
    for m in declarations::demarrage::manquants_de_la_fiche(F::a_juger(&l.retenue))? {
        if !matches!(m.sert, cases_des_fiches::Sert::Exigee(_)) {
            continue;
        }
        let mut lettres = m.libelle.chars();
        let libelle: String = lettres.next().into_iter().flat_map(char::to_lowercase).chain(lettres).collect();
        if !a_remplir.contains(&libelle) {
            a_remplir.push(libelle);
        }
    }
    Ok(if erreurs > 0 {
        socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Refuse, &format!("{} erreur{} : {}", erreurs, pluriel(erreurs), nommer(true)?))
    } else if !a_remplir.is_empty() {
        socle::ecran::Pastille::de(socle::ecran::EtatDEcran::AFaire, &format!("à remplir : {}", a_remplir.join(", ")))
    } else if a_verifier > 0 {
        socle::ecran::Pastille::de(socle::ecran::EtatDEcran::AFaire, &format!("à vérifier : {}", nommer(false)?))
    } else {
        socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Fait, "complet")
    })
}

/// Le geste qui archive une fiche, et celui qui la reactive.
pub(crate) const ARCHIVER: Affiche = Affiche::new("Archiver");
pub(crate) const REACTIVER: Affiche = Affiche::new("Réactiver");

/// UN SPECTACLE A NOMMER : l'import n'a lu que son numero d'objet, son titre est « A COMPLETER »
/// (`import::proposee::A_COMPLETER`).
pub(crate) fn a_nommer(titre: Option<&str>) -> bool {
    titre.is_some_and(|t| t.trim().eq_ignore_ascii_case(import::proposee::A_COMPLETER))
}

/// Ce que l'en-tete d'une fiche dit de ses erreurs (`n`, celles de gravite « erreur ») : le titre de l'encart, aucun sans
/// erreur, et sa note.
pub(crate) fn erreurs_dites(n: usize) -> (Option<String>, &'static str) {
    let titre = match n {
        0 => None,
        1 => Some("Un champ à corriger".to_string()),
        n => Some(format!("{} champs à corriger", n)),
    };
    (titre, if n > 1 { "marqués ci-dessous" } else { "marqué ci-dessous" })
}

/// Un etablissement qu'un engagement choisit : son NIC (vide : le siege), son nom, son ouverture et son dernier jour s'il
/// est ferme, et ce que l'option en dit.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ChoixEtablissement {
    periode_dit: Option<String>,
    /// Le NIC de l'etablissement ; aucun pour le siege (un engagement du siege n'en ecrit pas).
    nic: Option<droit::fiche::Nic>,
    nom: String,
    ouverture: Option<socle::date::Jour>,
    fermeture: Option<socle::date::Jour>,
}

/// CE QU'UN ENGAGEMENT CHOISIT quand la compagnie a d'autres etablissements que le siege : le siege (`nic` absent) puis
/// chacun, nomme par son nom et sa commune, avec son ouverture, et son dernier jour s'il est ferme (un engagement passe
/// le garde). `None` : un seul etablissement, rien a choisir.
pub(crate) fn choix_d_etablissement(ctx: &Contexte) -> R<Option<Vec<ChoixEtablissement>>> {
    let principal = ctx.entreprise.nic_principal();
    let autres: Vec<(droit::fiche::Etablissement, Option<socle::date::Jour>)> = droit::contexte::histoire_des_etablissements(ctx.entreprise_brute().etablissements.as_deref())?
        .into_iter()
        .filter(|(e, _)| e.nic.dite() != principal)
        .collect();
    if autres.is_empty() {
        return Ok(None);
    }
    let nom_du_siege = match ctx.entreprise.commune_affichage.remplie().or(ctx.entreprise.commune.portee()) {
        Some(commune) => format!("Le siège, {}", commune),
        None => "Le siège".to_string(),
    };
    let mut out = vec![ChoixEtablissement { periode_dit: None, nic: None, nom: nom_du_siege, ouverture: None, fermeture: None }];
    for (e, fermeture) in autres {
        // Un etablissement se choisit par son NIC : sans lui, il ne se choisit pas.
        let Some(nic) = e.nic.dite().cloned() else { continue };
        let commune = e.commune_affichage.remplie().or(e.commune.portee());
        let nom = [e.libelle.remplie(), commune].into_iter().flatten().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(", ");
        // Son ouverture, et son dernier jour s'il est ferme, tels que l'option les dit.
        let periode_dit = e.ouverture.map(|o| match &fermeture {
            Some(f) => format!("ouvert le {}, jusqu'au {}", o.jj_mm_aaaa(), f.jj_mm_aaaa()),
            None => format!("ouvert le {}", o.jj_mm_aaaa()),
        });
        let nom = if nom.is_empty() { nic.to_string() } else { nom };
        out.push(ChoixEtablissement { periode_dit, nom, nic: Some(nic), ouverture: e.ouverture, fermeture });
    }
    Ok(Some(out))
}

/// Les lignes des autres etablissements demandent-elles s'ils emploient moins de onze salaries dans leur zone ? Oui quand
/// la compagnie en a au moins onze (`EffectifsParAnnee::onze`) : son siege paie alors un versement mobilite, et chaque
/// etablissement celui de sa commune s'il n'est pas coche (`droit::bareme::surcharger`). Un effectif inconnu compte sous
/// le seuil : la coche ne se montre pas.
pub(crate) fn versement_mobilite_des_etablissements(ctx: &Contexte) -> R<bool> {
    Ok(ctx.effectif()?.onze(ctx.aujourdhui.annee()))
}

/// La racine des donnees du poste (`contexte.RACINE`) : `PUPPETPAIE_DONNEES`,
/// sinon le dossier `prive/` voisin du code, sinon le code lui-meme. LA LIGNE DE COMMANDE SEULEMENT (`moteur COMMANDE`) :
/// une route recoit sa compagnie (`o["racine"]`, `Contexte::racine`) et ne lit jamais cette
/// variable -- la fenetre sert ses compagnies dans un seul processus.
pub fn racine_du_poste() -> PathBuf {
    if let Some(e) = std::env::var_os("PUPPETPAIE_DONNEES").filter(|e| !e.is_empty()) {
        return PathBuf::from(e);
    }
    compagnie::installation::dossier_reel()
}

/// `DOCUMENTS_IDENTITE` : ou va chaque image.
fn documents_identite(quoi: documents::SorteDImage) -> &'static [&'static str] {
    match quoi {
        documents::SorteDImage::Signature => &[
            "les contrats d'engagement", "l'AEM en PDF", "l'attestation employeur (AER)",
            "le certificat Congés Spectacles",
            "le certificat de travail et le reçu pour solde de tout compte",
        ],
        documents::SorteDImage::Cachet => &["l'attestation employeur (AER), case « Cachet de l'entreprise »"],
        documents::SorteDImage::Logo => &[
            "les bulletins de paie", "les contrats d'engagement",
            "le certificat de travail et le reçu pour solde de tout compte",
        ],
    }
}

/// La personne qui signe, telle que la fiche Employeur la nomme, en forme lisible.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Signataire {
    /// Son prenom et son nom ; vide quand la fiche ne dit pas qui signe.
    pub(crate) nom: Option<String>,
    pub(crate) fonction: Option<String>,
}

/// `signataire_de` : la personne qui signe, telle que la fiche Employeur la nomme, en forme lisible.
pub(crate) fn signataire_de(ent: &droit::fiche::ChampsEntreprise) -> Signataire {
    let Some(s) = ent.signataire.dite() else { return Signataire { nom: None, fonction: None } };
    let lisible = |affichage: &Option<String>, brut: &Option<String>| -> Option<String> {
        match affichage.remplie() {
            Some(v) => Some(v.to_string()),
            None => brut.portee().map(champs::titre),
        }
    };
    let complet: Vec<String> = [lisible(&s.prenom_affichage, &s.prenom), lisible(&s.nom_affichage, &s.nom)].into_iter().flatten().collect();
    Signataire { nom: (!complet.is_empty()).then(|| complet.join(" ")), fonction: s.fonction.en_texte() }
}

/// `identite/identite.json` des gabarits : pour qui la signature a ete posee, et quand (`poser-identite` l'ecrit).
#[derive(Debug, Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegistreIdentite {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) signature: Option<PoseePour>,
}

/// La personne pour qui une image est posee, et le jour.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PoseePour {
    /// La personne qui signait ; vide quand la fiche ne le disait pas.
    pub(crate) de: Option<String>,
    pub(crate) le: socle::date::Jour,
}

/// Le registre des images posees, lu par sa forme ; vide s'il n'existe pas. Sa seule lecture.
pub(crate) fn registre_identite(dossier: &Path) -> R<RegistreIdentite> {
    let p = dossier.join("identite.json");
    if !p.exists() {
        return Ok(RegistreIdentite::default());
    }
    disque::forme::lire_fichier(&p, "Le registre des images de la compagnie (gabarits/identite/identite.json) ne se lit pas.")
}

/// UNE IMAGE DE L'IDENTITE (signature, cachet, logo) : posee ou non, dessinee par le logiciel (le cachet), son fichier et
/// sa forme quand elle est posee, les documents qui la portent ; la signature dit pour qui elle est posee. La route
/// `identite` en fait le rang de son ecran (`identite::rang_de_l_image`).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ImageIdentite {
    pub(crate) pose: bool,
    pub(crate) automatique: bool,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "format_ecrit")]
    pub(crate) format: Option<fabrique_pdf::alleger::FormatDImage>,
    #[serde(skip_serializing_if = "Option::is_none", with = "socle::paris::ecrit::seconde::option")]
    pub(crate) quand: Option<socle::paris::Moment>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::fichiers::ecrire_chemin")]
    fichier: Option<PathBuf>,
    pub(crate) documents: &'static [&'static str],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) signataire: Option<Signataire>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) posee_pour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) autre_personne: Option<bool>,
}

/// Le format d'une image posee, ecrit par son nom (`png`, `jpg`, `svg`), l'extension de son fichier.
fn format_ecrit<S: serde::Serializer>(f: &Option<fabrique_pdf::alleger::FormatDImage>, s: S) -> Result<S::Ok, S::Error> {
    match f {
        Some(f) => s.serialize_str(f.nom()),
        None => s.serialize_none(),
    }
}

/// `identite` : ce qui est pose (signature, cachet, logo), et depuis quand.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Identite {
    pub(crate) signature: ImageIdentite,
    pub(crate) cachet: ImageIdentite,
    pub(crate) logo: ImageIdentite,
}

/// `identite` : ce qui est pose (signature, cachet, logo), et depuis quand. `gabarits` est celui du poste
/// (`contexte.GABARITS`).
pub(crate) fn identite(ctx: &Contexte, gabarits: &Path) -> R<Identite> {
    let dossier = gabarits.join("identite");
    let image = |quoi: documents::SorteDImage| -> R<ImageIdentite> {
        let pose = fabrique_pdf::alleger::FormatDImage::TOUS.into_iter().map(|f| (dossier.join(format!("{}{}", quoi.nom(), f.extension())), f)).find(|(c, _)| c.exists());
        let mut e = ImageIdentite {
            pose: pose.is_some(),
            automatique: quoi == documents::SorteDImage::Cachet,
            dossier: None,
            format: None,
            quand: None,
            fichier: None,
            documents: documents_identite(quoi),
            signataire: None,
            posee_pour: None,
            autre_personne: None,
        };
        match pose {
            None => e.dossier = Some(dossier.clone()),
            Some((f, format)) => {
                let st = std::fs::metadata(&f).map_err(|x| socle::echec::du_disque(&f, &x).reclasser(Classe::Disque))?;
                e.format = Some(format);
                // Datee hors du calendrier, l'image posee se dit sans sa date.
                e.quand = disque::fichiers::mtime(&st).map(socle::paris::Moment::a_la_seconde);
                e.fichier = Some(f);
            }
        }
        Ok(e)
    };
    let mut signature = image(documents::SorteDImage::Signature)?;
    // LA SIGNATURE EST CELLE D'UNE PERSONNE : celle que la fiche Employeur nomme sous « Qui signe ». Si l'image a ete
    // posee pour une autre, la page le dit.
    let signataire = signataire_de(&ctx.entreprise);
    let pour = if signature.pose { registre_identite(&dossier)?.signature.and_then(|s| s.de) } else { None };
    signature.autre_personne = Some(matches!((&pour, &signataire.nom), (Some(p), Some(n)) if p != n));
    signature.posee_pour = pour;
    signature.signataire = Some(signataire);
    Ok(Identite { signature, cachet: image(documents::SorteDImage::Cachet)?, logo: image(documents::SorteDImage::Logo)? })
}

impl Identite {
    /// Les trois images, dans l'ordre ou l'ecran les montre.
    pub(crate) fn images(&self) -> [(documents::SorteDImage, &ImageIdentite); 3] {
        [(documents::SorteDImage::Signature, &self.signature), (documents::SorteDImage::Cachet, &self.cachet), (documents::SorteDImage::Logo, &self.logo)]
    }
}

/// `boite_liee` : peut-on envoyer, et les signatures reviennent-elles seules ?
/// Une seule reponse aux deux : la boite est posee, avec ses serveurs (`compagnie::boite::disponible`). Ne lit
/// jamais ce mot de passe : l'adresse (`compte`), et si un secret existe.
pub(crate) fn boite_liee(ctx: &Contexte) -> R<bool> {
    if compagnie::demo::branchement(&ctx.racine)?.joue() {
        return Ok(true);
    }
    compagnie::boite::disponible(&ctx.racine)
}

/// CE QUE LA CONFIGURATION DIT D'ELLE-MEME, dans la phrase et le bandeau de `etat` et de `configuration` : le nom de la
/// compagnie, le compte de ses fiches, leurs erreurs (toutes fiches comptees). Une
/// fiche ne se lit ici que pour ses erreurs ; ses cases se lisent quand on
/// l'ouvre (`fiche`), les listes quand on les ouvre (`liste_des_fiches`).
pub(crate) struct ConfigurationDeLaPage {
    nom: Option<String>,
    salaries: usize,
    spectacles: usize,
    erreurs: Option<socle::ecran::Pastille>,
}

/// La route `configuration` : sa phrase, et ce que le bandeau en montre.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ConfigurationDite {
    phrase: Phrase,
    /// Ce que le bandeau en montre, comme la route `etat` le rend.
    bandeau: BandeauDeLaPage,
}

/// La route `configuration`. ELLE EST AUSSI LA PREUVE D'UNE MISE A JOUR : une installation la demande au programme neuf
/// avant de le poser (`compagnie::maj::controler` : « lit-il NOS donnees ? ») ; elle lit donc tout ce que la compagnie
/// a ecrit : ses fiches, ses engagements, les demandes de fiche parties, sa signature et son logo.
/// CE QU'UNE COMPAGNIE FICTIVE DIT D'UN ENVOI : rien ne part, la reponse est jouee.
pub(crate) fn encart_fictive() -> super::Encart {
    super::Encart::de(socle::ecran::EtatDEcran::Information, "Compagnie fictive", "Rien ne part : la réponse est là aussitôt ; en vrai, elle peut prendre quelques jours.")
}

pub(crate) fn configuration_dite(ctx: &Contexte) -> R<ConfigurationDite> {
    engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_jour(ctx.aujourdhui))?;
    crate::fiches::fiches_attendues(&ctx.racine)?;
    identite(ctx, &ctx.gabarits())?;
    let configuration = configuration(ctx)?;
    Ok(ConfigurationDite { phrase: dire_la_configuration(&configuration), bandeau: BandeauDeLaPage::de(&configuration) })
}

/// Ce que la configuration dit d'elle-meme, a la date du jour.
fn configuration(ctx: &Contexte) -> R<ConfigurationDeLaPage> {
    let du_jour;
    let ctx = if ctx.lue_au == ctx.aujourdhui {
        ctx
    } else {
        du_jour = ctx.au(&ctx.aujourdhui)?;
        &du_jour
    };
    // LES ERREURS DE CONFIGURATION, toutes fiches comptees, que la phrase de la configuration dit : une valeur saisie et fausse,
    // les memes que la pastille de chaque fiche. Une case vide n'en est jamais une : ce qu'un acte exige, « Pour demarrer »
    // le dit. La fiche de l'employeur se juge avec ses autres etablissements, tels que la fiche les dit en dernier. Une
    // valeur qui ne se lit plus y compte par sa seule anomalie (`fiches::avec_les_illisibles`).
    fn erreurs_de<F: SorteDeFiche>(ctx: &Contexte, cle: &F::Cle, plate: F::Plate) -> R<usize> {
        Ok(avec_les_illisibles::<F>(ctx, Some(cle), anomalies_enregistrees::<F>(&F::retenue(plate))?).iter().filter(|a| a.gravite == champs::Gravite::Erreur).count())
    }
    let autres = ctx.etablissements_dits();
    let employeur = droit::fiche::ChampsEntreprise { etablissements: (!autres.is_empty()).then_some(autres), ..ctx.entreprise.clone() };
    // La compagnie se nomme comme sa fiche la montre (comblee : son nom d'affichage se deduit de sa raison sociale).
    let nom = comblee::<droit::fiche::FicheEntrepriseDatee>(&<droit::fiche::FicheEntrepriseDatee as SorteDeFiche>::retenue(employeur.clone()))?.nommee().map(str::to_string);
    let mut erreurs = erreurs_de::<droit::fiche::FicheEntrepriseDatee>(ctx, &(), employeur)?;
    for (k, v) in ctx.salaries.iter() {
        erreurs += erreurs_de::<droit::fiche::FicheSalarieDatee>(ctx, k, v.champs.clone())?;
    }
    for (k, v) in ctx.spectacles.iter() {
        erreurs += erreurs_de::<droit::fiche::FicheSpectacleDatee>(ctx, k, v.clone())?;
    }
    let erreurs = (erreurs > 0).then(|| socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Refuse, &format!("{} erreur{} de configuration", erreurs, if erreurs > 1 { "s" } else { "" })));
    // CE QUI MANQUE POUR PAYER (le taux AT/MP, l'effectif, la convention) se demande sur la chose a qui il manque : la
    // case de la fiche Employeur, et « Pour démarrer », qui la nomme (`declarations::demarrage::route`) ; la paie qui en a
    // besoin le refuse a son calcul. Le bandeau, qui est sur tous les ecrans, ne le redit pas.
    Ok(ConfigurationDeLaPage {
        nom,
        salaries: ctx.salaries.len(),
        spectacles: ctx.spectacles.len(),
        erreurs,
    })
}

/// LES NUMEROS D'OBJET SANS TITRE (importes des DSN, « A COMPLETER »), archives : la phrase sous laquelle la liste des
/// spectacles les groupe ; aucun, aucune.
pub(crate) fn numeros_sans_titre(ctx: &Contexte) -> Option<String> {
    let sans_titre: Vec<&droit::fiche::ChampsSpectacle> = ctx.spectacles.values().filter(|s| s.archivee() && s.titre.portee().is_some_and(|t| t.trim().eq_ignore_ascii_case("a completer"))).collect();
    // L'annee ou chaque numero a ete demande (`NumeroObjetSpectacle::annee_de_la_demande`).
    let ans: Vec<socle::mois::Annee> = sans_titre.iter().filter_map(|s| s.numero_objet.dite().and_then(droit::fiche::NumeroObjetSpectacle::annee_de_la_demande)).collect();
    match (sans_titre.len(), ans.iter().min(), ans.iter().max()) {
        (0, _, _) => None,
        (n, de, a) => {
            let s = if n > 1 { "s" } else { "" };
            // Aucun numero ne dit l'annee de sa demande : la phrase n'en dit pas.
            let annees: String = de
                .map(|de| match a.filter(|a| *a != de) {
                    Some(a) => format!(" (demandé{} de {} à {})", s, de, a),
                    None => format!(" (demandé{} en {})", s, de),
                })
                .into_iter()
                .collect();
            Some(format!("{} numéro{} sans titre, trouvé{} dans les DSN{} : les nommer si vous savez à quel spectacle ils étaient (cliquer sur la ligne).", n, s, s, annees))
        }
    }
}

/// LA DEDUCTION FORFAITAIRE SPECIFIQUE VUE DE LA FICHE D'UN SALARIE : l'option est celle de l'employeur, dans la fiche de
/// l'entreprise (son libelle, `libelles` de la table) ; la fiche du salarie dit si elle s'applique
/// (`calcul::deduction_forfaitaire` decide). La route `fiche` le dit sous la profession du salarie. `None` : la compagnie
/// ne l'exerce pas, et la fiche du salarie n'en a aucune case (`si_entreprise` de `champs-base.json`).
pub(crate) fn deduction_forfaitaire_dite(ctx: &Contexte) -> R<Option<String>> {
    let Some(option) = ctx.entreprise.deduction_forfaitaire_option.code() else { return Ok(None) };
    let nom = cases_des_fiches::champ(NomDeFiche::Entreprise, CaseEntreprise::DeductionForfaitaireOption)?.and_then(|c| c.libelles).and_then(|l| l.de(option).map(str::to_string)).filter(|n| !n.is_empty());
    let nom = match nom {
        Some(n) => n,
        None => option.to_string(),
    };
    Ok(Some(format!("La compagnie l'applique (fiche de l'employeur) : « {} ».", nom)))
}

// ------------------------------------------------------------- l'historique

/// `SORTES` : les sortes de pieces produites d'un mois que le bilan nomme, dans son ordre, et leur mot (la sorte d'un nom :
/// `SorteDePieceProduite::du_nom`).
const SORTES: [(documents::SorteDePieceProduite, &str); 5] = [
    (documents::SorteDePieceProduite::Bulletins, "bulletins"),
    (documents::SorteDePieceProduite::Contrat, "contrats"),
    (documents::SorteDePieceProduite::Dpae, "DPAE"),
    (documents::SorteDePieceProduite::Dsn, "DSN"),
    (documents::SorteDePieceProduite::CertificatsCs, "certificats CS"),
];

/// Les AEM que l'ancien logiciel a laissees dans les sorties d'un mois (`AEM_…`) : pas une piece produite ; le bilan les
/// nomme apres les autres.
const AEM_DE_L_ANCIEN_LOGICIEL: (&str, &str) = ("AEM_", "AEM");

/// `mois_connus` : les mois saisis et les mois produits, du plus recent au plus
/// ancien -- `(mois, fichiers du dossier de sortie)`.
pub(crate) fn mois_connus(lu: &droit::contexte::LuDeLaCompagnie, courant: Mois) -> R<Vec<(Mois, Vec<NomDeFichier>)>> {
    let racine = &lu.racine;
    let mut vus: BTreeSet<Mois> = engagement::stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.mois_saisis(courant)?.into_iter().collect();
    vus.extend(documents::sorties_du_mois::mois_des_sorties(racine)?);
    let mut out = Vec::new();
    for mois in vus.into_iter().rev() {
        let fichiers = documents::sorties_du_mois::SortiesDuMois::du_mois(racine, mois)?.noms(documents::DossierDuMois::Sorties)?;
        out.push((mois, fichiers));
    }
    Ok(out)
}

/// Ou en est la DSN d'un mois, telle que l'Historique la lit : l'etat lu (`compagnie::etat_dsn`), ou « en_retard » pour
/// une DSN a deposer passee l'echeance.
#[derive(Debug, Clone, Copy)]
enum DsnDuBilan {
    Lue(Etat),
    EnRetard,
}

impl serde::Serialize for DsnDuBilan {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            DsnDuBilan::Lue(e) => e.serialize(s),
            DsnDuBilan::EnRetard => s.serialize_str("en_retard"),
        }
    }
}

/// UN MOIS DE L'HISTORIQUE : le mois et son titre, s'il a des documents (`produit`), ou en est sa DSN, sa pastille, le
/// jour du depot, ses documents en mots, son echeance, s'il se corrige, s'il est tenu avant ce logiciel, le geste qui
/// l'ouvre tant qu'il n'est pas fini (`reprendre`), ce qu'il reste a y faire une fois le mois passe (`reste_dit`), ses sortes et ses fichiers, et si son exercice
/// est clos (`clos_dit` le dit en mots). Un mois dont la DSN ne se lit pas (une fiche Employeur incomplete) ne dit que
/// ses fichiers (`MoisDuBilan::nu`).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct MoisDuBilan {
    mois: Mois,
    titre: String,
    produit: bool,
    dsn: Option<DsnDuBilan>,
    saisi_dit: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pastille: Option<socle::ecran::Pastille>,
    depose_le: Option<socle::paris::InstantOuJour>,
    depose_dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    documents_dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    echeance: Option<socle::date::Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    echeance_depot: Option<declarations::echeance_dsn::EcheanceDite>,
    /// S'il se corrige ; aucun tant que son calcul attend la demande (`redire`).
    #[serde(skip_serializing_if = "Option::is_none")]
    corrigeable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    importe: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reprendre: Option<crate::etapes::Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reste_dit: Option<&'static str>,
    sortes: Vec<&'static str>,
    fichiers: Vec<NomDeFichier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clos: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clos_dit: Option<&'static str>,
    /// Ce que son calcul (l'echeance, ce qui reste a faire) attend, dit en une phrase, tant qu'une valeur d'une fiche est
    /// a saisir de nouveau ; aucun : rien n'attend.
    #[serde(skip_serializing_if = "Option::is_none")]
    attend: Option<String>,
    /// Le geste qui ouvre la demande, quand une valeur d'une fiche a saisir de nouveau l'empeche de se calculer ou de se
    /// lire (`redire::la_demande`) ; aucun : rien n'attend.
    #[serde(skip_serializing_if = "Option::is_none")]
    redire: Option<crate::ecran::AOuvrir<crate::SansCharge>>,
}

/// Ce que l'Historique dit d'un mois ou il reste a faire, a cote du geste qui le reprend.
const RESTE_A_FAIRE: &str = "reste à faire";

/// Ce que l'Historique dit d'un mois dont l'exercice est clos.
const CLOS: &str = "clos";

/// Ce que l'Historique dit quand aucun mois n'est connu.
pub(crate) const AUCUN_MOIS: &str = "Aucun mois";

/// LE GESTE QUI REPREND UN MOIS OU IL RESTE A FAIRE, depuis l'Historique : le mois dans la page Paie (`etat-du-mois`) ;
/// une DSN en retard, sa boite de depot (`etapes::deposer_dsn`) : elle s'y fabrique, et part, en retard, du geste
/// qu'on y choisit.
fn reprendre_le_mois(mois: Mois, dsn_en_retard: bool) -> crate::etapes::Action {
    let libelle = "Reprendre ce mois".to_string();
    if dsn_en_retard {
        crate::etapes::deposer_dsn(mois, None, libelle)
    } else {
        crate::etapes::action(Route::EtatDuMois, crate::etapes::ChargeMois { mois }, None, libelle)
    }
}

/// Le titre d'un mois de l'Historique : son nom en clair, la premiere lettre en capitale (« Novembre 2026 »).
fn titre_du_mois(mois: Mois) -> String {
    socle::texte::majuscule(&mois.libelle(socle::mois::Graphie::Accentuee))
}

impl MoisDuBilan {
    /// S'IL DEMANDE QU'ON LE VOIE : il reste a faire, ou il ne se lit pas (son geste le reprend, ou sa demande s'ouvre).
    pub(crate) fn demande_quelque_chose(&self) -> bool {
        self.reprendre.is_some() || self.redire.is_some()
    }

    /// Un mois qui ne se lit pas : ses fichiers, rien a corriger, et pourquoi (sa pastille le dit) ; il reste a faire.
    fn nu(mois: Mois, fichiers: &[NomDeFichier], pourquoi: String) -> MoisDuBilan {
        MoisDuBilan {
            mois,
            titre: titre_du_mois(mois),
            produit: !fichiers.is_empty(),
            dsn: None,
            saisi_dit: "saisi",
            pastille: Some(socle::ecran::Pastille { couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Refuse), mots: pourquoi }),
            depose_le: None,
            depose_dit: None,
            documents_dit: None,
            echeance: None,
            echeance_depot: None,
            corrigeable: None,
            importe: None,
            reprendre: Some(reprendre_le_mois(mois, false)),
            reste_dit: Some(RESTE_A_FAIRE),
            sortes: Vec::new(),
            fichiers: fichiers.to_vec(),
            clos: None,
            clos_dit: None,
            attend: None,
            redire: None,
        }
    }

    /// Le mois qu'une valeur d'une fiche a saisir de nouveau empeche de se lire (le refus `e`, `Contexte::exiger_lisible`) : sa
    /// pastille dit la valeur, son geste ouvre la demande ; il n'y a rien d'autre a y reprendre d'ici la.
    fn en_attente(mois: Mois, fichiers: &[NomDeFichier], e: &socle::echec::Echec, redire: crate::ecran::AOuvrir<crate::SansCharge>) -> MoisDuBilan {
        MoisDuBilan { reprendre: None, reste_dit: None, redire: Some(redire), ..MoisDuBilan::nu(mois, fichiers, e.phrase.clone()) }
    }
}

/// `bilan_des_mois` : chaque mois connu, du plus recent au plus ancien, avec ou
/// en est sa DSN (en mots), s'il se corrige, et quelles SORTES de documents il
/// a. L'etat de la DSN : « passee » (bilan OK), « refusee », « attente »,
/// « a_deposer », « en_retard » ; la meme lecture que les
/// rappels : le journal des depots, et lui seul.
///
/// CHAQUE MOIS SE LIT SEUL (« Le logiciel est doux ») : un mois qui ne se lit pas (une paie ecrite abimee, une piece, un
/// calcul impossible, une case qui manque) se rend nu, avec sa phrase ; les autres se rendent. Seule une panne du disque
/// remonte.
pub(crate) fn bilan_des_mois(m: &mut Moteur, ctx: &Contexte, mois: &[(Mois, Vec<NomDeFichier>)]) -> R<Vec<MoisDuBilan>> {
    let mut out = Vec::new();
    for (le_mois, noms) in mois {
        out.push(match bilan_du_mois(m, ctx, *le_mois, noms) {
            Ok(b) => b,
            Err(e) if e.classe == Some(Classe::Disque) => return Err(e),
            Err(e) => match crate::redire::demande_du_refus(&e) {
                Some(redire) => MoisDuBilan::en_attente(*le_mois, noms, &e, redire),
                None => MoisDuBilan::nu(*le_mois, noms, format!("Ce mois ne se lit pas : {}", e.phrase)),
            },
        });
    }
    Ok(out)
}

/// Le bilan du mois `le_mois` (`bilan_des_mois`), dont `noms` sont les fichiers.
fn bilan_du_mois(m: &mut Moteur, ctx: &Contexte, le_mois: Mois, noms: &[NomDeFichier]) -> R<MoisDuBilan> {
    {
        // CE QUI EST ECRIT SE LIT TOUJOURS : l'etat de la DSN au journal (`compagnie::etat_dsn`, lu une fois), le jour de
        // son depot, les documents du mois, l'exercice clos.
        let importe = compagnie::etat_dsn::importe(&ctx.lu, le_mois)?;
        let lu = compagnie::etat_dsn::du_mois(ctx, le_mois, None)?;
        let depose = lu.deposee();
        // CE QUI SE CALCULE (`calcul_du_mois` : l'echeance, que l'effectif de la fiche Employeur fixe ; ce qui reste a
        // faire) peut attendre une valeur a saisir de nouveau : la demande reste sur ce calcul (`redire`), et le reste du
        // mois se lit.
        let calcule = match calcul_du_mois(m, ctx, le_mois, &lu, importe) {
            Ok(c) => Ok(c),
            Err(e) => match crate::redire::demande_du_refus(&e) {
                Some(redire) => Err((redire, e.phrase)),
                None => return Err(e),
            },
        };
        let calcul = calcule.as_ref().ok();
        let retard = calcul.is_some_and(|c| c.retard);
        let trop_tard = calcul.is_some_and(|c| c.trop_tard);
        let pas_encore = calcul.is_some_and(|c| c.fenetre == FenetreDeDepot::PasEncore);
        let de_la_sorte = |s: documents::SorteDePieceProduite| noms.iter().any(|n| documents::SorteDePieceProduite::du_nom(n.texte()).is_some_and(|(x, _)| x == s));
        let mut sortes: Vec<&'static str> = SORTES.iter().filter(|(s, _)| de_la_sorte(*s)).map(|(_, l)| *l).collect();
        let (aem, mot_aem) = AEM_DE_L_ANCIEN_LOGICIEL;
        if noms.iter().any(|n| n.texte().starts_with(aem)) {
            sortes.push(mot_aem);
        }
        // Un mois tenu avant : ses bulletins sont ceux de l'ancien logiciel, que l'import garde.
        if importe && !import::mois::bulletins_repris(&ctx.lu, le_mois)?.is_empty() {
            sortes.insert(0, "bulletins repris");
        }
        // LES AER DE FRANCE TRAVAIL : rangees avec les documents des salaries (`sorties/<mois>/envoi/`), pas a la
        // racine du mois ; elles se nomment avec les autres sortes.
        let aer = documents::PieceDuMois::Aer;
        let noms_de_l_envoi = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, le_mois)?.noms(aer.dossier())?;
        if noms_de_l_envoi.iter().any(|n| n.texte().starts_with(aer.sorte().prefixe()) && n.texte().ends_with(".pdf")) {
            // Avant les AEM, ou en dernier.
            let rang = match sortes.iter().position(|s| *s == mot_aem) {
                Some(r) => r,
                None => sortes.len(),
            };
            sortes.insert(rang, "attestations AER");
        }
        let a_faire = calcul.is_some_and(|c| c.a_faire);
        // CE QUE LA PASTILLE DIT, et sa couleur (`socle::ecran::couleur_de_l_etat`) : une DSN qui attend son bilan, ou dont
        // l'ancien logiciel garde la trace, n'est rien que la compagnie ait a faire -- une information, en gris.
        // Une DSN a deposer suit sa fenetre (`Echeance::fenetre`) : grise avant son premier jour, bleue jusqu'a
        // l'echeance, orange ensuite, et grise quand elle ne se depose plus.
        let ce_mois_ci = Mois::du_jour(&ctx.aujourdhui);
        let (couleur, mots) = match lu.etat {
            _ if retard => (couleur_de_l_etat(EtatDEcran::EnRetard), "DSN en retard"),
            Etat::Refusee | Etat::ADeposer if trop_tard => ("gris", "DSN pas déclarée, trop tard pour la déposer"),
            Etat::Passee => ("vert", "DSN passée"),
            Etat::Attente => ("gris", "DSN partie, bilan attendu"),
            Etat::Refusee => ("rouge", "DSN refusée"),
            Etat::Importee => ("vert", "DSN déclarée avant PuppetPaie"),
            Etat::SansTrace => ("gris", "tenu avant PuppetPaie — sa DSN est celle de l'ancien logiciel"),
            Etat::ADeposer if le_mois > ce_mois_ci => ("gris", "à venir"),
            Etat::ADeposer if pas_encore => ("gris", "mois en cours"),
            Etat::ADeposer => (couleur_de_l_etat(EtatDEcran::AFaire), "DSN à déposer"),
        };
        let quand = if depose { lu.quand.clone() } else { None };
        let clos = m.exercice_clos(le_mois.annee())?;
        Ok(MoisDuBilan {
            mois: le_mois,
            titre: titre_du_mois(le_mois),
            produit: !noms.is_empty(),
            dsn: Some(if retard { DsnDuBilan::EnRetard } else { DsnDuBilan::Lue(lu.etat) }),
            saisi_dit: "saisi",
            pastille: Some(socle::ecran::Pastille { couleur, mots: mots.to_string() }),
            depose_dit: match (depose, &quand) {
                (true, Some(q)) => Some(format!("le {}", q.jour().jj_mm_aaaa())),
                _ => None,
            },
            depose_le: quand,
            documents_dit: Some(if sortes.is_empty() { "aucun document".to_string() } else { sortes.join(" · ") }),
            echeance: calcul.map(|c| c.echeance.jour),
            echeance_depot: calcul.map(|c| c.echeance.dite()).transpose()?,
            // Deposee, passee, et l'echeance derriere : la correction part dans
            // la DSN du mois courant.
            corrigeable: calcul.map(|c| lu.partie() && c.en_retard && !importe),
            importe: Some(importe),
            reprendre: a_faire.then(|| reprendre_le_mois(le_mois, retard)),
            reste_dit: (a_faire && !(lu.etat == Etat::ADeposer && le_mois >= ce_mois_ci)).then_some(RESTE_A_FAIRE),
            sortes,
            fichiers: noms.to_vec(),
            clos: Some(clos),
            clos_dit: clos.then_some(CLOS),
            attend: calcule.as_ref().err().map(|(_, phrase)| phrase.clone()),
            redire: calcule.err().map(|(redire, _)| redire),
        })
    }
}

/// CE QUE LE BILAN D'UN MOIS CALCULE (`calcul_du_mois`), quand rien n'attend : l'echeance de sa DSN, si elle est
/// passee (`en_retard`), ou en est sa fenetre de depot, si la DSN a deposer est en retard (`retard`) ou ne se depose plus
/// (`trop_tard`), et s'il reste a faire (`a_faire`).
struct CalculDuMois {
    echeance: declarations::echeance_dsn::Echeance,
    en_retard: bool,
    fenetre: FenetreDeDepot,
    retard: bool,
    trop_tard: bool,
    a_faire: bool,
}

/// LE CALCUL DU BILAN DE `le_mois` (`bilan_du_mois`), sur l'etat de sa DSN `lu`. L'echeance, que l'effectif de la fiche
/// Employeur fixe (`echeance_dsn::de_la_compagnie`) ; une DSN a deposer passee l'echeance est en retard, puis ne se
/// depose plus. CE QUI RESTE A FAIRE DANS LA PAGE PAIE : une DSN a deposer, refusee ou en retard, ou une DSN passee dont la paie a change depuis, tant
/// que l'annule-et-remplace est admis (`etat_remplacement`). Le reste se lit dans l'Historique : un mois fini n'a plus de
/// chemin vers la page Paie.
fn calcul_du_mois(m: &mut Moteur, ctx: &Contexte, le_mois: Mois, lu: &compagnie::etat_dsn::EtatDsn, importe: bool) -> R<CalculDuMois> {
    let echeance = declarations::echeance_dsn::de_la_compagnie(ctx, le_mois)?;
    let en_retard = echeance.passee_au(&ctx.aujourdhui);
    let fenetre = echeance.fenetre(&ctx.aujourdhui)?;
    let trop_tard = lu.a_faire() && fenetre == FenetreDeDepot::Fermee;
    let a_faire = match lu.etat {
        _ if importe => false,
        // La DSN de l'ancien logiciel, et la saisie qui ajoute au mois : ce qui reste a declarer va dans une DSN
        // suivante (`import::mois::dsn_de_l_ancien_logiciel`).
        Etat::Importee => import::mois::dsn_de_l_ancien_logiciel(ctx, le_mois)?.is_some_and(|d| d.engagements > 0),
        Etat::Passee => m.etat_remplacement(le_mois, None)?.a_envoyer,
        Etat::Attente => false,
        Etat::Refusee | Etat::ADeposer => !trop_tard,
        Etat::SansTrace => true,
    };
    let retard = lu.etat == Etat::ADeposer && fenetre == FenetreDeDepot::EnRetard;
    Ok(CalculDuMois { echeance, en_retard, fenetre, retard, trop_tard, a_faire })
}

impl MoisDuBilan {
    /// SA LIGNE DANS L'HISTORIQUE : son titre, sa pastille et ou en est sa DSN, et sa
    /// cloture ; le geste qui le reprend quand il reste a faire (`actions`), et dessous, deplie, ce qu'il a produit,
    /// envoye et recu (`historique-mois`, sur la charge que `charge` fait du mois).
    pub(crate) fn en_rang<C, V: Default, X: Default>(self, charge: impl FnOnce(crate::historique_mois::ChargeHistoriqueMois) -> C) -> crate::ecran::RangDeLEcran<C, V, X> {
        let mut dit: Vec<String> = self.attend.into_iter().collect();
        dit.extend(self.reprendre.is_some().then_some(self.reste_dit).flatten().map(String::from));
        let etat = [self.depose_dit, self.clos_dit.map(String::from)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        crate::ecran::RangDeLEcran {
            pastille: self.pastille,
            etat: (!etat.is_empty()).then_some(etat),
            actions: self.reprendre.into_iter().collect(),
            redire: self.redire,
            ..crate::ecran::RangDeLEcran::qui_deplie(self.titre, dit, Route::HistoriqueMois, charge(crate::historique_mois::ChargeHistoriqueMois::du_mois(self.mois)))
        }
    }
}

/// Ce que l'Historique montre de chaque mois.
pub(crate) fn historique(m: &mut Moteur, ctx: &Contexte) -> R<Vec<MoisDuBilan>> {
    bilan_des_mois(m, ctx, &mois_de_l_historique(ctx)?)
}

/// Les mois de l'Historique, du plus recent au plus ancien, et leurs fichiers.
pub(crate) fn mois_de_l_historique(ctx: &Contexte) -> R<Vec<(Mois, Vec<NomDeFichier>)>> {
    let mut mois = mois_connus(&ctx.lu, Mois::du_jour(&ctx.aujourdhui))?;
    // Les mois tenus avant ce logiciel sont des mois comme les autres : l'Historique les montre aussi.
    for im in import::mois::mois_importes(&ctx.lu)? {
        if !mois.iter().any(|(x, _)| *x == im) {
            mois.push((im, Vec::new()));
        }
    }
    mois.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(mois)
}

// ----------------------------------------------------------- les referentiels

/// Ce que la liste du genre dit des cinq avantages en nature du bloc 54 (`AutreElementDeRevenuBrut::avantage_en_nature`).
fn genre_en_clair(a: AutreElementDeRevenuBrut) -> Option<&'static str> {
    match a {
        AutreElementDeRevenuBrut::AvantageRepas => Some("repas"),
        AutreElementDeRevenuBrut::AvantageLogement => Some("logement"),
        AutreElementDeRevenuBrut::AvantageVehicule => Some("véhicule"),
        AutreElementDeRevenuBrut::AvantageNtic => Some("NTIC"),
        AutreElementDeRevenuBrut::AvantageAutres => Some("autres"),
        AutreElementDeRevenuBrut::SommeVerseeParUnTiers
        | AutreElementDeRevenuBrut::FraisRemboursesAuForfait
        | AutreElementDeRevenuBrut::FraisPrisEnChargeParLEmployeur
        | AutreElementDeRevenuBrut::FraisRemboursesAuReel
        | AutreElementDeRevenuBrut::DeductionForfaitaireSpecifique
        | AutreElementDeRevenuBrut::Participation
        | AutreElementDeRevenuBrut::Interessement
        | AutreElementDeRevenuBrut::AbondementPee
        | AutreElementDeRevenuBrut::AbondementPei
        | AutreElementDeRevenuBrut::AbondementRetraiteCollectif
        | AutreElementDeRevenuBrut::TitresRestaurant
        | AutreElementDeRevenuBrut::TransportsPublics
        | AutreElementDeRevenuBrut::TransportsPersonnels
        | AutreElementDeRevenuBrut::DroitDAuteur
        | AutreElementDeRevenuBrut::DroitDeDoublage
        | AutreElementDeRevenuBrut::DroitDeRediffusion
        | AutreElementDeRevenuBrut::AvantagesDePreretraite
        | AutreElementDeRevenuBrut::CetVersUneEpargneRetraite
        | AutreElementDeRevenuBrut::PrestationsFamiliales
        | AutreElementDeRevenuBrut::FraisReintegresDfs
        | AutreElementDeRevenuBrut::CetEnPointsRafp
        | AutreElementDeRevenuBrut::ParticipationInteressementImmediats
        | AutreElementDeRevenuBrut::NouveauTypeA
        | AutreElementDeRevenuBrut::NouveauTypeB
        | AutreElementDeRevenuBrut::PpveVerseeImmediatement
        | AutreElementDeRevenuBrut::PpveAffecteeAUnPlan
        | AutreElementDeRevenuBrut::ServicesALaPersonne
        | AutreElementDeRevenuBrut::ChequesVacances
        | AutreElementDeRevenuBrut::CotisationPatronaleSante
        | AutreElementDeRevenuBrut::CotisationPrevoyanceRetraiteSupplementaire
        | AutreElementDeRevenuBrut::NouveauTypeC
        | AutreElementDeRevenuBrut::NouveauTypeD
        | AutreElementDeRevenuBrut::NouveauTypeE => None,
    }
}

/// L'aide du choix « Lieu » d'une ligne de frais.
const LIEU_AIDE: &str = "Où dort et mange le salarié : hors de la métropole, la limite exonérée change.";

/// Un code et son libelle, dans une liste ou l'on choisit (le genre d'un avantage, le lieu d'une ligne de frais, un
/// metier, un motif) ; ce que le choix dit de lui-meme une fois choisi (`dit` : un motif de rupture) ; le groupe sous
/// lequel il se range dans la liste (`groupe` : la famille d'un metier), la liste etant deja dans l'ordre des groupes.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Choix {
    code: String,
    libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    defaut: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    groupe: Option<String>,
    /// Un trait le separe des choix d'avant (`apres_un_trait` : la premiere des rubriques sous la barre, apres celles
    /// qui sont citees pour le salarie, `liste::ListeLongue::Rubriques`).
    #[serde(skip_serializing_if = "Option::is_none")]
    trait_avant: Option<bool>,
    /// Ce que ce choix ouvre : les parties d'une valeur faite de parties (`catalogue::Forme::Parties`), ou les cases du
    /// geste dont il est une case qui ne valent que pour lui (la nature d'un contrat repris,
    /// `importation::nature::geste_de_la_nature`). Une partie ou une case qu'aucun choix n'ouvre est toujours la ; une
    /// qu'un choix ouvre n'est la que quand l'un de ceux qui l'ouvrent est choisi ; une case que les choix de plusieurs
    /// cases ouvrent, quand chacune a choisi l'un des siens (la categorie d'un metier cree, `metiers::geste_qui_cree`).
    #[serde(skip_serializing_if = "Option::is_none")]
    ouvre: Option<Vec<&'static str>>,
    /// Le document qui montre ce choix, qu'on ouvre a cote de lui (le bulletin d'exemple d'un modele du bulletin).
    #[serde(skip_serializing_if = "Option::is_none")]
    exemple: Option<DocumentMontre<crate::bulletin::ChargeModele>>,
}

/// UN DOCUMENT QU'UNE ROUTE NOMME POUR QU'ON LE REGARDE (un aperçu, un exemple, une image posee). La route le nomme par
/// la route qui le rend et sa charge (`C` ; qui lit la reponse en ligne de commande l'obtient par elles), par l'adresse
/// ou la fenetre sert ce meme document a la page, et par son libelle. Le bulletin d'exemple de chaque modele du bulletin
/// sur la fiche Employeur (`bulletin-modele-apercu`, `bulletin::adresse_apercu`) ; la signature, le tampon et le logo
/// de l'ecran Signature & tampon (`identite-image`, `identite::adresse_de_l_image`).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct DocumentMontre<C> {
    libelle: &'static str,
    route: Route,
    charge: C,
    adresse: String,
}

impl<C> DocumentMontre<C> {
    /// Le document que la route `route` rend pour la charge `charge`, servi a la page a l'adresse `adresse`, et dit
    /// `libelle`.
    pub(crate) fn nomme(libelle: &'static str, route: Route, charge: C, adresse: String) -> DocumentMontre<C> {
        DocumentMontre { libelle, route, charge, adresse }
    }
}

impl DocumentMontre<crate::bulletin::ChargeModele> {
    /// Le bulletin d'exemple du modele `modele`, ouvert par le lien `libelle`.
    pub(crate) fn du_modele(libelle: &'static str, modele: droit::fiche::ModeleBulletin) -> Self {
        DocumentMontre::nomme(libelle, Route::BulletinModeleApercu, crate::bulletin::ChargeModele { modele }, crate::bulletin::adresse_apercu(modele))
    }
}

impl Choix {
    /// Un code et son libelle, sans defaut.
    pub(crate) fn de(code: impl std::fmt::Display, libelle: impl std::fmt::Display) -> Choix {
        Choix { code: code.to_string(), libelle: libelle.to_string(), defaut: None, dit: None, groupe: None, trait_avant: None, ouvre: None, exemple: None }
    }

    /// Le meme, qu'un petit trait separe des choix d'avant.
    pub(crate) fn apres_un_trait(self) -> Choix {
        Choix { trait_avant: Some(true), ..self }
    }

    /// Le document qui le montre.
    pub(crate) fn montre_par(self, exemple: DocumentMontre<crate::bulletin::ChargeModele>) -> Choix {
        Choix { exemple: Some(exemple), ..self }
    }

    /// Le code que le choix porte.
    pub(crate) fn code(&self) -> &str {
        &self.code
    }

    /// Ce que la liste en montre.
    pub(crate) fn libelle(&self) -> &str {
        &self.libelle
    }

    /// Ce que le choix dit de lui-meme une fois choisi.
    pub(crate) fn disant(self, dit: Option<String>) -> Choix {
        Choix { dit, ..self }
    }

    /// Le groupe ou il se range.
    pub(crate) fn sous(self, groupe: Option<String>) -> Choix {
        Choix { groupe, ..self }
    }

    /// Les cases de son geste qu'il ouvre, celles qui ne valent que pour lui (aucune : il n'en ouvre pas).
    pub(crate) fn ouvrant(self, cases: Vec<&'static str>) -> Choix {
        Choix { ouvre: Some(cases), ..self }
    }
}

/// CE QUE LES CASES D'UNE CARTE QUI SE CHOISISSENT DANS LES LISTES FIXES OFFRENT (`Forme::ChoixRendu`), sous la cle de
/// leur case : la transaction d'une fin de contrat (S21.G00.62.008), le type d'un preavis (ceux qui se saisissent,
/// S21.G00.62.006 ; chacun ouvre les dates quand il en a). Ce qui se choisit dans les fiches (salarie, spectacle, metier,
/// etablissement) est rendu avec l'ecran du mois, relu a chaque lecture (`choix_des_fiches`, `mois::NouvelleCarte`) ; le
/// motif de la fin et les modeles de contrat, propres au contrat, avec la carte de chaque paie (`mois::CarteRendue`) ; les
/// motifs de recours, avec la nature (`NatureDeLaPage::choix`).
#[derive(Debug, Clone, serde::Serialize)]
struct ChoixDesCases {
    transaction: Vec<Choix>,
    preavis: Vec<Choix>,
}

/// CE QUE LES CASES D'UNE CARTE QUI SE CHOISISSENT DANS LES FICHES OFFRENT (`Forme::ChoixRendu`), sous la cle de leur
/// case : les salaries et les spectacles courants (une archive reste dans la configuration, ou elle se relit et se
/// reactive), les metiers du deroulant (ceux de Configuration › Métiers, la seule liste : `metiers::metiers`, chacun sous
/// sa famille), les etablissements autres que le siege (aucun choisi : le siege ; un seul etablissement : rien). La route
/// `saisie` les rend avec la carte neuve du mois (`mois::NouvelleCarte`).
pub(crate) fn choix_des_fiches(ctx: &Contexte) -> R<BTreeMap<&'static str, Vec<Choix>>> {
    use engagement::saisie::Champ;
    let mut cles: Vec<&IdSalarie> = ctx.salaries_actifs();
    cles.sort();
    // Une liste sans choix dit pourquoi et ou aller, par son choix vide.
    let ou_aller = |choix: Vec<Choix>, pourquoi: &str| match choix.is_empty() {
        true => vec![Choix::de("", pourquoi)],
        false => choix,
    };
    let salaries = ou_aller(cles.into_iter().map(|k| Choix::de(k, ctx.nomme(k))).collect(), match ctx.salaries.is_empty() {
        true => "Aucun encore : Configuration › Salariés",
        false => "Aucun actif : Configuration › Salariés",
    });
    let spectacles: Vec<Choix> = ctx
        .spectacles_actifs()
        .into_iter()
        // Un spectacle sans titre ne s'offre pas tant que sa fiche ne le dit pas : sa case vide ne ferme pas l'ecran du
        // mois (AGENTS, « Le logiciel est doux »), et on ne lui invente pas de nom.
        .filter_map(|k| ctx.spectacles[k].titre.as_ref().map(|t| Choix::de(k, t)))
        .collect();
    let spectacles = ou_aller(spectacles, match (ctx.spectacles.is_empty(), ctx.spectacles_actifs().is_empty()) {
        (true, _) => "Aucun encore : Configuration › Spectacles",
        (false, true) => "Aucun actif : Configuration › Spectacles",
        (false, false) => "Sans titre : à donner dans Configuration › Spectacles",
    });
    let metiers = choix_des_metiers(ctx, false)?;
    let etablissements = choix_d_etablissement(ctx)?
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let libelle = [Some(e.nom.clone()), e.periode_dit.clone()].into_iter().flatten().collect::<Vec<_>>().join(" — ");
            e.nic.map(|n| Choix::de(n, libelle))
        })
        .collect();
    Ok(BTreeMap::from([
        (Champ::Salarie.nom(), salaries),
        (Champ::Spectacle.nom(), spectacles),
        (Champ::Metier.nom(), metiers),
        (Champ::Etablissement.nom(), etablissements),
    ]))
}

/// LES METIERS QUE LA CASE « Métier » D'UNE CARTE OFFRE, deja dans l'ordre de leurs familles (`metiers::metiers`), chacun
/// sous la sienne : leur libelle, ou leur libelle au feminin (`feminin` : pour une salariee, comme le libelle que la paie
/// imprime, `droit::emplois::resoudre`).
pub(crate) fn choix_des_metiers(ctx: &Contexte, feminin: bool) -> R<Vec<Choix>> {
    Ok(super::metiers::metiers(ctx)?
        .iter()
        .map(|m| Choix::de(&m.code, if feminin { &m.feminin } else { &m.libelle }).sous(Some(m.famille.to_string())))
        .collect())
}

/// LES PARTIES DES CASES D'UNE CARTE FAITES DE PARTIES, sous la cle de leur case, tirees de leur forme
/// (`catalogue::Forme::de_la_case`).
fn parties_des_cases() -> BTreeMap<&'static str, Vec<crate::catalogue::PartieEcrite>> {
    engagement::saisie::Champ::TOUS
        .iter()
        .filter_map(|c| match Forme::de_la_case(*c) {
            Forme::Parties(p) => Some((c.nom(), p.iter().map(crate::catalogue::Partie::ecrite).collect())),
            _ => None,
        })
        .collect()
}

/// UNE RUBRIQUE QUI PAIE, telle que la ligne d'une carte la saisit : son code et son libelle, et ce que la page en tire
/// sans rien decider (ses cles et leurs formes, ses genres, ses lieux, ses mots, d'ou elle vient).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct RubriqueDeLaPage {
    /// CE QUI EXPLIQUE UNE CLE QUI SE CHOISIT, au survol de sa case, sous le nom de la cle : le lieu d'une nuitee ou d'un
    /// repas (`LIEU_AIDE`) ; une cle qui n'a pas d'aide n'y est pas.
    aides_des_choix: BTreeMap<&'static str, &'static str>,
    code: droit::catalogue::CodeDeRubrique,
    libelle: String,
    /// CE QUE SES CLES QUI SE CHOISISSENT OFFRENT (`Forme::ChoixRendu`), sous le nom de la cle : le genre d'un avantage en
    /// nature, le lieu d'une ligne de nuitee ou de repas ; une cle qu'elle ne dit pas n'y est pas.
    choix: BTreeMap<&'static str, Vec<Choix>>,
    /// Oui : d'ou elle vient se lit sous le « i » de sa ligne, quand on l'ouvre (`d_ou_vient_la_rubrique`, route
    /// `d-ou-vient-la-rubrique`) ; non : son fondement n'est pas releve.
    a_son_fondement: bool,
    dit: Option<String>,
    /// Les mots autour des nombres de sa ligne (Leandre, 25/11/2026 : « d'abord la quantité, ensuite quoi, et ensuite le
    /// taux. Comme ça suit la phrase ») : apres le premier, avant le second, apres le second (« 10 Heure de travail à
    /// 20,00 € », « 1 512,40 € Majoration à 10 % ») ; le nombre seul d'une ligne au montant prend le dernier.
    mots: [&'static str; 3],
    /// LES CLES QU'UNE LIGNE DE CETTE RUBRIQUE DIT, toutes et seules (`engagement::ligne::FormeSaisie`), chacune sa
    /// forme : la page les ecrit, `null` pour une case vide, et fait cocher ses jours dans le calendrier.
    cles: Vec<CleDeLaLigne>,
    /// LA CLE DE SA QUANTITE, dans l'unite de la rubrique (`engagement::ligne::QuantiteDeLigne::cle` : `{"cachets": 2}`),
    /// quand une ligne en dit une (`cles`).
    quantite: Option<&'static str>,
}

/// Une cle d'une ligne de paie telle que la page la saisit : son nom, sa forme (`Forme::de_la_cle`), sa place
/// (`engagement::ligne::Cle::place` : le territoire d'un frais au pied de son « Détail » ; `rendue` : la route du mois la
/// rend ligne par ligne) et le rang de sa colonne
/// parmi les colonnes fixes des lignes (`engagement::ligne::FormeSaisie::colonne`, `ColonneDeLigne` ; `None` : elle n'en
/// a pas, elle se dit ailleurs, `place`). S'il est obligatoire (`obligatoire` : son etoile rouge se pose a cote de sa
/// case tant qu'elle est vide) et ce que dit son survol (`survol`) : ses lecteurs (`CeQueLitUneCase`) ; son aide, sous
/// son « i », quand elle en a une (`aide` : le genre d'un avantage en nature, `aide_de_la_cle`).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct CleDeLaLigne {
    cle: &'static str,
    libelle: &'static str,
    forme: Forme,
    place: engagement::carte::PlaceDeLaCase,
    colonne: Option<usize>,
    obligatoire: bool,
    survol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    aide: Option<engagement::ligne::AideCitee>,
}

/// La fiche 827 de net-entreprises, que l'aide du genre d'un avantage en nature cite (`aide_de_la_cle`).
const FICHE_827: socle::adresse::Url = socle::adresse::Url::du_moteur("https://net-entreprises.custhelp.com/app/answers/detail_dsn/a_id/827/");

/// L'AIDE D'UNE CLE D'UNE LIGNE, sous son « i », et sa reference (`engagement::ligne::AideCitee`) : le genre d'un avantage
/// en nature, que la DSN declare (type d'autre element de revenu brut, S21.G00.54.001, `droit::autre_revenu_brut`) ;
/// aucune ailleurs.
fn aide_de_la_cle(c: engagement::ligne::Cle) -> Option<engagement::ligne::AideCitee> {
    match c {
        engagement::ligne::Cle::Genre => Some(engagement::ligne::AideCitee {
            // La fiche, en un clic : son adresse est deposee (`atelier/reference/sources/net-entreprises-base-connaissances/LISEZ-MOI.md`).
            lire: vec![droit::source::TexteALire::page("Lire la fiche 827", &FICHE_827)],
            ..engagement::ligne::AideCitee::de(
                "Un bien ou un service que la compagnie met à disposition du salarié ou lui fournit, gratuitement ou à un prix inférieur à sa valeur réelle : des repas, un logement, un véhicule, un téléphone ou un ordinateur, ou un autre avantage.",
                "Net-entreprises, fiche 827 : « Les avantages en nature sont constitués par la mise à disposition ou la fourniture par l'employeur à ses salariés d'un bien ou d'un service à titre gratuit ou à un prix inférieur à leur valeur réelle. Les différents types d'avantages en nature sont la fourniture de repas, de logement, de véhicule, d'outils issus des nouvelles technologies de l'information et de la communication (NTIC - téléphone mobile, micro-ordinateur, etc.) ou de tout autre avantage. »",
            )
        }),
        _ => None,
    }
}

/// UNE COLONNE FIXE DES LIGNES D'UNE CARTE (`engagement::ligne::COLONNES` : « Rubrique, Jours, Quantité, Taux,
/// Montant »), toujours la, meme vide, sur toutes les lignes : son rang (`colonne`), la cle qui la titre (`cle`), son titre, la forme de la cle qui la
/// titre (sa largeur), son etoile (celle de la seule rubrique) et son survol, ceux de cette cle (`CeQueLitUneCase`). Le
/// montant que le moteur calcule d'une ligne s'y montre, en texte ; une ligne au montant l'y tape.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ColonneDeLigne {
    colonne: usize,
    cle: &'static str,
    titre: &'static str,
    forme: Forme,
    survol: String,
}

/// LES COLONNES FIXES DES LIGNES (`ColonneDeLigne`), dans leur ordre.
fn colonnes_de_ligne() -> Vec<ColonneDeLigne> {
    engagement::ligne::COLONNES
        .iter()
        .enumerate()
        .map(|(colonne, c)| {
            // Une colonne fixe n'est pas celle des heures (`engagement::ligne::COLONNES`) : rien de sa rubrique ne la change.
            let lit = CeQueLitUneCase::DeLaCle(*c);
            // Aucun titre ne porte d'etoile (Leandre, 13/12/2026 : « pas la colonne où il y a la petite étoile, mais
            // vraiment dans la case ») : celle d'une case se pose dans elle tant qu'elle est vide (`CleDeLaLigne::obligatoire`).
            ColonneDeLigne { colonne, cle: c.nom(), titre: libelle_de_la_cle(*c), forme: Forme::de_la_cle(*c), survol: lit.survol() }
        })
        .collect()
}

/// CE QUE LIT UNE CASE D'UNE LIGNE DE PAIE, celles de la ligne (`DeLaCle`) comme celles de chacun de ses jours : ses
/// lecteurs, la paie (le calcul), une declaration (la DSN), le contrat, et s'il en est un qui ne se fait pas sans elle
/// (`droit::cases_des_fiches::Sert` : `Exigee`, elle est obligatoire ; `Utile`, il se fait sans elle). Chaque lecteur est
/// celui du moteur :
/// - la rubrique, la quantite, le taux (ou la base et le pourcentage, ou le montant), le taux majore : la paie ne se
///   calcule pas sans eux (`engagement::ligne::LignePaie::paiement`, `MajorationDHeures::payee`) ; la rubrique et la
///   quantite s'ecrivent au contrat et a la DSN, le taux au contrat (`documents::avenant`, `declarations::dsn`) ;
/// - les jours : une ligne sans jour ne fait ni contrat ni DSN (`engagement::engagements`, « Sans eux il n'y a ni début,
///   ni fin, ni contrat ») ; ceux des mois suivants s'ecrivent au contrat ;
/// - les heures par unite d'une rubrique qui n'a pas de forfait d'heures (`HeuresExigees`, `Rubrique::heures_a_saisir`) :
///   la paie ne se calcule pas sans elles (`engagement::engagements`, `heures_dites`), et la DSN les declare ;
/// - les heures par unite d'une rubrique qui a son forfait, le genre d'un avantage : la DSN les lit, et prend sans eux ce
///   que la rubrique dit ;
/// - le lieu et le detail d'un jour : seul le contrat les ecrit (`documents::avenant`) ;
/// - la quantite d'un jour : la paie la lit (la part de la ligne, sinon : `LignePaie::quantites_des_jours`), le contrat
///   l'ecrit ;
/// - l'amplitude d'un jour : la paie la lit (`engagement::amplitude`) ; vide, elle vaut non, sauf un jour dont les
///   heures passent forcement l'amplitude, que la paie compte coche : elle n'est obligatoire que ce jour-la
///   (`mois::lignes_rendues`, `engagement::amplitude::jours_au_dela`) ; le restaurant d'un jour
///   d'un repas : la paie le lit (`engagement::frais_au_dela`) ; vide, il vaut non ; la facture d'un jour, la paie la lit ; vide, elle ne relève rien ;
/// - ce qu'une ligne de frais dit sous elle (son territoire, son pays, son palier, ses cases) : la paie les lit ;
/// - le mois rappele d'un rappel de salaire : il dit la paie qui le paie (`engagement::lignes_du_calcul`), donc le mois
///   que la DSN regularise (`declarations::produire_regularisations`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CeQueLitUneCase {
    DeLaCle(engagement::ligne::Cle),
    /// Les heures par unite d'une rubrique qui n'a pas de forfait d'heures (`Rubrique::heures_a_saisir`).
    HeuresExigees,
    QuantiteDuJour,
    DetailDuJour,
    /// Une case qu'un jour coche (`engagement::ligne::CaseCochee`, `engagement::ligne::cases_du_jour`).
    CaseDuJour,
}

impl CeQueLitUneCase {
    /// Ce que lit la cle `c` d'une ligne de la rubrique `r` : ses heures, exigees quand elle n'a pas de forfait d'heures.
    pub(crate) fn de_la_cle(r: &Rubrique, c: engagement::ligne::Cle) -> CeQueLitUneCase {
        match c {
            engagement::ligne::Cle::Heures if r.heures_a_saisir() => CeQueLitUneCase::HeuresExigees,
            c => CeQueLitUneCase::DeLaCle(c),
        }
    }

    /// Ses lecteurs (`droit::cases_des_fiches::Sert`).
    fn sert(self) -> droit::cases_des_fiches::Sert {
        use droit::cases_des_fiches::{ActeExigeant as A, Sert};
        use engagement::ligne::Cle as C;
        let exigee = |a: &[A]| Sert::Exigee(a.to_vec());
        let utile = |a: &[A]| Sert::Utile { gestes: a.to_vec(), sinon: None };
        match self {
            CeQueLitUneCase::DeLaCle(c) => match c {
                C::Rubrique | C::Quantite => exigee(&[A::Paie, A::Contrat, A::Dsn]),
                C::Taux => exigee(&[A::Paie, A::Contrat]),
                C::Base | C::TauxMajoration | C::Montant | C::Majore | C::Pays => exigee(&[A::Paie]),
                C::MoisRappele => exigee(&[A::Paie, A::Dsn]),
                C::Dates => exigee(&[A::Contrat, A::Dsn]),
                C::Planning | C::Lieu => utile(&[A::Contrat]),
                C::Heures | C::Genre => utile(&[A::Dsn]),
                C::Territoire | C::Affectation | C::Cases => utile(&[A::Paie]),
            },
            CeQueLitUneCase::HeuresExigees => exigee(&[A::Paie, A::Dsn]),
            CeQueLitUneCase::QuantiteDuJour => utile(&[A::Paie, A::Contrat]),
            CeQueLitUneCase::DetailDuJour => utile(&[A::Contrat]),
            CeQueLitUneCase::CaseDuJour => utile(&[A::Paie]),
        }
    }

    /// Un lecteur ne se fait-il pas sans elle ? Son titre porte alors l'etoile rouge.
    pub(crate) fn obligatoire(self) -> bool {
        matches!(self.sert(), droit::cases_des_fiches::Sert::Exigee(_))
    }

    /// CE QUE DIT SON SURVOL, tire de ses lecteurs, le plus court : « Compte dans la paie », « Écrit au contrat »,
    /// « Écrit au contrat et à la DSN », « Compte dans la paie, écrit au contrat et à la DSN ».
    pub(crate) fn survol(self) -> String {
        use droit::cases_des_fiches::{ActeExigeant as A, Sert};
        let actes = match self.sert() {
            Sert::Exigee(a) | Sert::Utile { gestes: a, .. } => a,
        };
        let compte = actes.iter().any(|a| matches!(a, A::Paie | A::PaieIntermittent | A::Bulletin | A::Certificat));
        let ou: Vec<&str> = actes
            .iter()
            .filter_map(|a| match a {
                A::Contrat => Some("au contrat"),
                A::Dsn => Some("à la DSN"),
                A::Dpae => Some("à la DPAE"),
                A::Paie | A::PaieIntermittent | A::Bulletin | A::Certificat | A::Envoi => None,
            })
            .collect();
        let ou = match ou.split_last() {
            None => None,
            Some((dernier, [])) => Some(dernier.to_string()),
            Some((dernier, debut)) => Some(format!("{} et {}", debut.join(", "), dernier)),
        };
        match (compte, ou) {
            (true, Some(ou)) => format!("Compte dans la paie, écrit {}", ou),
            (true, None) => "Compte dans la paie".to_string(),
            (false, Some(ou)) => format!("Écrit {}", ou),
            (false, None) => String::new(),
        }
    }
}

/// Ce que l'ecran ecrit au-dessus de la case d'une cle sur une ligne de la forme `forme` : celui de la cle
/// (`libelle_de_la_cle`), sauf le prix de l'abonnement de transport, qui n'est pas une base.
fn libelle_dans(forme: engagement::ligne::FormeSaisie, c: engagement::ligne::Cle) -> &'static str {
    use engagement::ligne::{Cle, FormeSaisie};
    match (forme, c) {
        (FormeSaisie::Abonnement, Cle::Base) => "Prix",
        (_, autre) => libelle_de_la_cle(autre),
    }
}

/// Ce que l'ecran ecrit au-dessus de la case d'une cle d'une ligne de paie.
pub(crate) fn libelle_de_la_cle(c: engagement::ligne::Cle) -> &'static str {
    use engagement::ligne::Cle as C;
    match c {
        C::Rubrique => "Rubrique",
        C::Quantite => "Quantité",
        C::Taux => "Taux",
        C::Heures => "Heures",
        C::Base => "Base",
        C::TauxMajoration => "Pourcentage",
        C::Montant => "Montant",
        C::Genre => "Genre",
        C::Territoire => "Hors métropole",
        C::Pays => "Pays",
        C::Affectation => "Durée sur ce lieu",
        C::Cases => "Cases",
        C::Lieu => "Lieu",
        C::Dates => "Jours",
        C::Planning => "Mois suivants",
        C::Majore => "Taux majoré",
        C::MoisRappele => "Mois rappelé",
    }
}

/// LA CLE `c` D'UNE LIGNE DE LA RUBRIQUE `r` (de forme `forme`) EST-ELLE OBLIGATOIRE ? La paie ou une declaration ne se
/// fait pas sans elle, tire de ce que le moteur refuse sans elle : ses lecteurs (`CeQueLitUneCase::de_la_cle`, ce que sa
/// rubrique en lit : ses heures), sauf les jours d'un frais, qui ne font ni le contrat ni la DSN
/// (`engagement::LignePaie::fait_des_jours`) : la paie s'en passe, sauf celle d'une journee a l'etranger, dont la limite
/// est celle d'un jour (`engagement::journees_a_l_etranger` refuse sans eux).
pub(crate) fn cle_obligatoire(r: &Rubrique, forme: engagement::ligne::FormeSaisie, c: engagement::ligne::Cle) -> bool {
    use engagement::ligne::Cle;
    match c {
        Cle::Dates if forme.frais_sans_jours_exiges() => false,
        c => CeQueLitUneCase::de_la_cle(r, c).obligatoire(),
    }
}

/// La rubrique `r` telle que la page la saisit, a une compagnie de la convention `idcc` (aucune : elle n'en dit pas),
/// dont le « i » ne cite que ce qu'elle lit (`droit::source::Fondement::pour_la_convention`).
pub(crate) fn rubrique_de_la_page(r: &Rubrique, idcc: Option<&droit::fiche::Idcc>) -> R<RubriqueDeLaPage> {
    let Some(forme) = engagement::ligne::FormeSaisie::de(r)? else {
        return Err(socle::refus!(socle::du_logiciel!("La rubrique « {} » ne se saisit pas : le moteur la pose lui-même."), r.libelle));
    };
    let saisie = forme.cles();
    // Les mots autour de ses nombres, selon sa forme : une mention n'a que sa quantite, et rien ne la suit.
    let mots = match forme {
        engagement::ligne::FormeSaisie::Mention => ["", "", ""],
        // Ses heures, puis son pourcentage, « % », et « de » le taux horaire que la route ecrit apres lui
        // (`routes::mois::TauxEcrit`) : « [10] % de 10,00 € ».
        engagement::ligne::FormeSaisie::MajorationDHeures => ["", "", "%"],
        engagement::ligne::FormeSaisie::Pourcentage => ["€", "à", "%"],
        // Ses kilometres seuls, « km » apres eux (Leandre, 01/12/2026 : « Km est écrit à côté comme € ») : le moteur en
        // calcule le montant.
        engagement::ligne::FormeSaisie::FraisAuBareme => ["", "", "km"],
        // « 100 % Abonnement de transport à 86,00 € » (Leandre, 02/12/2026).
        engagement::ligne::FormeSaisie::Abonnement => ["%", "à", "€"],
        _ => ["", "à", "€"],
    };
    let cles: Vec<CleDeLaLigne> = saisie
        .iter()
        .map(|c| {
            let lit = CeQueLitUneCase::de_la_cle(r, *c);
            CleDeLaLigne {
                cle: c.nom(),
                libelle: libelle_dans(forme, *c),
                forme: Forme::de_la_cle(*c),
                place: c.place(),
                colonne: forme.colonne(*c),
                // Une ligne a toujours sa rubrique (`engagement::ligne::LignePaie::rubrique`) : sa case n'attend jamais.
                obligatoire: *c != engagement::ligne::Cle::Rubrique && cle_obligatoire(r, forme, *c),
                survol: lit.survol(),
                aide: aide_de_la_cle(*c),
            }
        })
        .collect();
    // Les valeurs de `genre`, quand la rubrique le demande : les cinq avantages en nature du bloc 54.
    let avec_genre = r.saisie.contains(&droit::catalogue::CaseSaisie::Genre) &&r.dsn_autres_bruts.is_some_and(AutreElementDeRevenuBrut::avantage_en_nature);
    let genres: Vec<Choix> = if avec_genre {
        AutreElementDeRevenuBrut::TOUS
            .iter()
            .filter_map(|g| genre_en_clair(*g).map(|libelle| Choix { defaut: Some(Some(*g) == r.dsn_autres_bruts), ..Choix::de(g.code(), libelle) }))
            .collect()
    } else {
        vec![]
    };
    // LE TERRITOIRE D'UNE LIGNE DE FRAIS QUI LE DIT (`engagement::ligne::Frais::territoire` : le repas, la nuitee, la
    // double residence, dont la limite hors de la metropole change, `engagement::a_un_lieu`), au pied de son « Détail » :
    // la metropole d'abord (rien a choisir), puis l'outre-mer et Monaco.
    let choix = |code: &str, libelle: &str| Choix::de(code, libelle);
    let lieux: Vec<Choix> = if saisie.contains(&engagement::ligne::Cle::Territoire) {
        std::iter::once(choix("", "Métropole")).chain(engagement::TerritoireHorsMetropole::TOUS.into_iter().map(|t| choix(t.texte(), t.dit()))).collect()
    } else {
        vec![]
    };
    // LE PAYS D'UNE JOURNEE A L'ETRANGER (`engagement::ligne::Frais::pays`) : chaque lieu de la table des missions
    // (`droit::missions::lieux`).
    let pays: Vec<Choix> = if saisie.contains(&engagement::ligne::Cle::Pays) {
        droit::missions::lieux()?.into_iter().map(|(c, l)| choix(c.texte(), &l)).collect()
    } else {
        vec![]
    };
    let mut offerts = BTreeMap::new();
    let mut aides_des_choix = BTreeMap::new();
    if !genres.is_empty() {
        offerts.insert(engagement::ligne::Cle::Genre.nom(), genres);
    }
    if !lieux.is_empty() {
        offerts.insert(engagement::ligne::Cle::Territoire.nom(), lieux);
        aides_des_choix.insert(engagement::ligne::Cle::Territoire.nom(), LIEU_AIDE);
    }
    if !pays.is_empty() {
        offerts.insert(engagement::ligne::Cle::Pays.nom(), pays);
    }
    // LE PALIER DE L'AFFECTATION SUR UN MEME LIEU d'une ligne de grand deplacement (`engagement::PalierDAffectation`),
    // sous « Avancé » (au pied du « Détail » d'un repas) : d'abord ce que le moteur compte depuis le lieu du travail de
    // chaque jour (rien a choisir, `engagement::affectation`), puis chaque palier, tel que sa liste le dit
    // (`socle::liste::ListeFermee`).
    if saisie.contains(&engagement::ligne::Cle::Affectation) {
        let mut paliers = vec![choix("", "Comptée par le logiciel (lieu du travail de chaque jour)")];
        for p in engagement::PalierDAffectation::TOUTES {
            paliers.push(choix(p.nom(), socle::liste::ListeFermee::libelle(p)?));
        }
        offerts.insert(engagement::ligne::Cle::Affectation.nom(), paliers);
    }
    Ok(RubriqueDeLaPage {
        quantite: engagement::ligne::QuantiteDeLigne::cle(r.unite).filter(|_| saisie.contains(&engagement::ligne::Cle::Quantite)),
        cles,
        aides_des_choix,
        choix: offerts,
        code: r.code.clone(),
        libelle: r.libelle.clone(),
        a_son_fondement: r.fondement.as_ref().and_then(|f| DOuVientLaRubrique::de(&f.pour_la_convention(idcc))).is_some(),
        dit: r.dit.clone(),
        mots,
    })
}

/// LES RUBRIQUES `codes` TELLES QU'UNE LIGNE LES SAISIT (`RubriqueDeLaPage`), au catalogue de la compagnie le jour
/// ou on la lit, chacune une fois. Une rubrique que le moteur pose (`saisie` vide) n'a pas de cases a saisir, ni une
/// rubrique que le catalogue n'a plus : elles n'y sont pas, et leur ligne se montre sans cases (sa paie dit son montant).
pub(crate) fn rubriques_de_la_page<'a>(ctx: &Contexte, codes: impl IntoIterator<Item = &'a droit::catalogue::CodeDeRubrique>) -> R<Vec<RubriqueDeLaPage>> {
    let cat = ctx.lu.catalogues()?.au(&ctx.lue_au)?;
    let codes: std::collections::BTreeSet<&droit::catalogue::CodeDeRubrique> = codes.into_iter().collect();
    cat.iter().filter(|r| codes.contains(&r.code) && !r.saisie.is_empty()).map(|r| rubrique_de_la_page(r, ctx.entreprise.idcc.dite())).collect()
}

/// D'ou vient la rubrique `code` (`DOuVientLaRubrique`), et son libelle ; `None` : son fondement n'est pas releve.
pub(crate) fn d_ou_vient_la_rubrique(ctx: &Contexte, code: &droit::catalogue::CodeDeRubrique) -> R<(String, Option<DOuVientLaRubrique>)> {
    let cat = ctx.lu.catalogues()?.au(&ctx.lue_au)?;
    let r = cat.iter().find(|r| r.code == *code).ok_or_else(|| socle::refus!("La rubrique {} n'est pas au catalogue de la compagnie.", code))?;
    Ok((r.libelle.clone(), r.fondement.as_ref().and_then(|f| DOuVientLaRubrique::de(&f.pour_la_convention(ctx.entreprise.idcc.dite())))))
}

/// D'OU VIENT UNE RUBRIQUE, sous le « i » de sa ligne (maquette validee par Leandre le 02/12/2026 : « on doit savoir
/// d'où vient la rubrique et qu'est-ce qu'elle veut dire ») : les textes qui la fondent (`d_ou` : la convention et son
/// IDCC, ou le passage d'un autre texte, chacun une fois), ce qu'en dit un article de convention (`citations`), et
/// chaque passage a lire (`lire`, `droit::source::lus` : la convention ouverte a son article, ou le passage d'un autre
/// texte recopie avec son nom). Quand les articles de plusieurs conventions sont cites ensemble, chaque citation porte le
/// nom de sa convention devant elle, et ces noms ne se redisent pas dans `d_ou` (absent quand il ne reste rien a y
/// dire). Tout vient du fondement que le catalogue livre (`droit::catalogue::Rubrique::fondement`).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct DOuVientLaRubrique {
    #[serde(skip_serializing_if = "Option::is_none")]
    d_ou: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    citations: Vec<String>,
    lire: Vec<droit::source::TexteALire>,
    /// Ces textes sont d'une autre convention que celle de la compagnie, faute de la sienne et de la loi
    /// (`droit::source::PassagesLus::DUneAutreConvention`) : la bulle se pose en bleu (maquette validee par Leandre le
    /// 02/12/2026 : « la couleur suffit »).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    d_une_autre_convention: bool,
}

impl DOuVientLaRubrique {
    /// D'ou vient la rubrique, des passages que sa compagnie lit (`Fondement::pour_la_convention`, ceux d'une autre
    /// convention dits tels), avec ce qu'ils disent (une route de lecture repond toujours) : chaque
    /// source par son nom, la convention d'un article du texte d'une convention par son libelle et son numero, un
    /// autre passage par son nom (`Source::nom_du_passage`), une source qui n'en dit aucun par son fichier depose. Une
    /// convention dont le releve ne se lit pas se dit par son numero, suivi de ce qui l'empeche. Un article du
    /// texte d'une convention dit sa citation (`citations`) ; quand ils sont de plusieurs conventions, chacune
    /// porte le nom de la sienne devant elle (Leandre, 02/12/2026 : la personne sait laquelle est laquelle).
    /// `None` : aucune source.
    fn de(lus: &droit::source::PassagesLus) -> Option<DOuVientLaRubrique> {
        let sources = lus.sources();
        if sources.is_empty() {
            return None;
        }
        let d_une_autre_convention = matches!(lus, droit::source::PassagesLus::DUneAutreConvention(_));
        // Un article du texte d'une convention : sa citation se dit dans `citations`, et la convention l'ouvre.
        let d_une_convention = |s: &droit::source::Source| s.article_de_convention().is_some();
        let mut conventions_citees: Vec<&droit::fiche::Idcc> = Vec::new();
        for i in sources.iter().filter(|s| d_une_convention(s)).filter_map(|s| s.convention()) {
            if !conventions_citees.contains(&i) {
                conventions_citees.push(i);
            }
        }
        let plusieurs = conventions_citees.len() > 1;
        let mut d_ou: Vec<String> = Vec::new();
        let mut citations = Vec::new();
        let mut cites = Vec::new();
        for s in sources {
            // Ce qui empeche de lire son releve se dit avec elle : la bulle ne le tait pas.
            let nom = match s.convention() {
                Some(i) => match droit::clauses::releve(Some(i)) {
                    Ok(Some(c)) => format!("{} (IDCC {})", c.libelle, i),
                    Ok(None) => format!("convention collective (IDCC {})", i),
                    Err(e) => format!("convention collective (IDCC {}) : {}", i, e.phrase),
                },
                None => match s.nom_du_passage() {
                    Some(n) => n,
                    None => s.texte.nom(),
                },
            };
            let idcc = s.convention().filter(|_| d_une_convention(s));
            match idcc {
                Some(_) if plusieurs => citations.push(format!("{} : « {} »", nom, s.citation)),
                Some(_) => citations.push(format!("« {} »", s.citation)),
                None => {}
            }
            if !(idcc.is_some() && plusieurs) && !d_ou.contains(&nom) {
                d_ou.push(nom);
            }
            cites.push((*s, idcc));
        }
        let lire = droit::source::lus(cites.iter().map(|(s, i)| (*s, *i)));
        let d_ou = if d_ou.is_empty() { None } else { Some(d_ou.join(" ; ")) };
        Some(DOuVientLaRubrique { d_ou, citations, lire, d_une_autre_convention })
    }
}

/// UNE NATURE DE CONTRAT telle que l'ecran la propose : ce que `contrats-base.json` en dit, et ce que la page en tire sans
/// rien decider (les faits a demander et le signalement, motif par motif ; ses mots).
#[derive(Debug, Clone, serde::Serialize)]
struct NatureDeLaPage {
    cle: droit::natures::NatureDeContrat,
    libelle: String,
    aide: String,
    mensuelle: bool,
    duree_indeterminee: bool,
    /// Un permanent ne se rattache a AUCUN spectacle : le numero d'objet (S21.G00.40.050) est INTERDIT hors des natures 02
    /// et 10 (CCH-11).
    spectacle: bool,
    motif_rupture_defaut: Option<MotifDeRupture>,
    /// Ce qu'offrent les cases de sa carte qui se choisissent dans sa nature, sous la cle de leur case : ses motifs de
    /// recours (`motif_recours`). Le motif de la fin, qui depend du contrat, est rendu avec la carte de chaque paie
    /// (`mois::CarteRendue`), les faits que ce motif appelle aussi (ses cases ouvertes).
    choix: BTreeMap<&'static str, Vec<Choix>>,
    motif_recours_exige: bool,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    quotite_defaut: Option<socle::grandeurs::Heures>,
    /// Le bouton qui propose la duree d'un temps plein. Si la fin se signale, et le choix vide des motifs de fin, c'est
    /// le contrat qui le dit, pas sa nature (`mois::Rupture`).
    temps_plein_dit: Option<String>,
    unite_quotite: natures::UniteDeQuotite,
}

/// Les natures de contrat, telles que l'ecran les DECRIT : toutes (celle d'un permanent engage avant que la case des
/// permanents se decoche aussi). Tout vient de `contrats-base.json`. Ce qu'une carte neuve PROPOSE se dit au mois
/// (`mois::NouvelleCarte`, `engagement::permanents::Permanents::natures_neuves`), et les cases d'une carte, celles de sa
/// nature, avec lui (`mois::SaisieDuMois::cartes_des_natures`).
fn natures() -> R<Vec<NatureDeLaPage>> {
    let toutes = natures::natures()?;
    // L'ordre est celui du fichier.
    let mut sortie = Vec::new();
    for n in toutes.iter() {
        let mut choix = BTreeMap::new();
        if let Some(motifs) = n.motifs_recours() {
            choix.insert(engagement::saisie::Champ::MotifRecours.nom(), motifs.iter().map(|m| Choix::de(m.code, &m.libelle)).collect());
        }
        if matches!(n.cle, natures::NatureDeContrat::Apprentissage | natures::NatureDeContrat::Cdi) {
            use droit::contrat_d_apprentissage::{AnneeDApprentissage, DiplomePrepare};
            choix.insert(engagement::saisie::Champ::AnneeDApprentissage.nom(), crate::catalogue::ecrits::<AnneeDApprentissage>()?);
            choix.insert(engagement::saisie::Champ::DiplomePrepare.nom(), crate::catalogue::ecrits::<DiplomePrepare>()?);
        }
        sortie.push(NatureDeLaPage {
            cle: n.cle,
            libelle: n.libelle.clone(),
            aide: n.aide.clone(),
            mensuelle: n.mensuelle(),
            duree_indeterminee: n.duree_indeterminee,
            spectacle: n.interdit(droit::rubrique!("S21.G00.40.050")).is_none_or(|s| s.is_empty()),
            motif_rupture_defaut: n.motif_rupture_par_defaut(),
            choix,
            motif_recours_exige: n.motif_recours_exige(),
            quotite_defaut: n.quotite_reference_defaut(),
            temps_plein_dit: n.quotite_reference_defaut().map(|h| format!("temps plein {} h", socle::texte::virgule(h))),
            unite_quotite: n.unite_quotite(),
        });
    }
    Ok(sortie)
}

/// Un niveau de complementaire sante que le bareme connait : son numero, sa cotisation (en % du PMSS) pour l'assure, le
/// conjoint et chaque enfant, et ce que le choix en dit.
#[derive(Debug, Clone)]
pub(crate) struct NiveauDeSante {
    pub(crate) niveau: droit::forme_bareme::NiveauDeGarantie,
    pub(crate) libelle: String,
}

/// Les niveaux de garantie que le bareme connait, pour la fiche salarie (`releve_svp_sante` de la rubrique `mutuelle` des
/// permanents), lus dans le bareme du jour avant son controle (`Contexte::bareme_fondu` : la couche de la convention les
/// porte, l'effectif n'y change rien), chacun dit par son taux de l'assure seul. Vide quand le bareme n'en porte pas ;
/// quand il ne se compose pas (le taux AT/MP, la convention, la surcouche), ce qui lui manque (`Err`, la phrase du
/// manque, celle que le bareme du jour refuse).
pub(crate) fn niveaux_sante(ctx: &Contexte) -> R<Result<Vec<NiveauDeSante>, String>> {
    let pile = match ctx.bareme_fondu(&ctx.aujourdhui) {
        Ok(Ok(p)) => p,
        Ok(Err(sans_valeur)) => return Ok(Err(socle::echec::Echec::from(sans_valeur).phrase)),
        Err(e) if e.dit_un_manque() => return Ok(Err(e.phrase)),
        Err(e) => return Err(e),
    };
    // La complementaire sante est celle des permanents : la couche de leur nature.
    let releve = pile.par_nature.get(&droit::natures::Paie::Mensuelle).and_then(|p| p.rubriques_ajoutees.as_ref()?.iter().find(|r| r.id == droit::forme_bareme::MUTUELLE)).and_then(|r| r.releve_svp_sante.as_ref());
    // Une couche sans releve de la complementaire n'en dit aucun niveau.
    Ok(Ok(releve
        .into_iter()
        .flat_map(|r| r.niveaux.iter())
        .map(|(n, t)| NiveauDeSante { niveau: n.clone(), libelle: format!("niveau {} — {} du PMSS pour l'assuré seul", n, socle::texte::pourcent(t.assure)) })
        .collect()))
}

// -------------------------------------------------------------------- l'etat

/// CE QUE LA PAGE LIT EN S'OUVRANT (`etat`) : la configuration verifiee et sa phrase, l'auteur, ce qu'une compagnie
/// fictive en dit. Ce qui dessine une carte ouverte se lit quand une carte s'ouvre (`CasesDesCartes`, route
/// `trousse-des-cartes`) : on ne charge que ce qu'on ouvre.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct EtatDeLaPage {
    phrase: Phrase,
    bandeau: BandeauDeLaPage,
    auteur: compagnie::auteur::Auteur,
    simulation: bool,
    coulisses: Option<Coulisses>,
    note_fictive: Option<super::Encart>,
    envoi_sans_mot_de_passe: bool,
    /// Le rond de l'assistant ; aucun : il n'est pas connecte.
    #[serde(skip_serializing_if = "Option::is_none")]
    assistant: Option<crate::assistant::BoutonDeLAssistant>,
    demo: Option<crate::accueil::suppression::MentionDemo>,
    commencer_par_l_import: bool,
}

/// CE QUI DESSINE UNE CARTE OUVERTE, le meme chaque mois (route `trousse-des-cartes`) : les listes fixes de ses cases, les
/// cles et les colonnes de ses lignes, les natures de contrat, les parties de ses cases et l'aide de chacune.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct CasesDesCartes {
    choix: ChoixDesCases,
    /// Les cles d'une ligne qui n'a pas encore de rubrique : la rubrique seule. Celles d'une ligne qui en a une viennent
    /// avec elle (`liste`, route `formes-des-rubriques`).
    cles_sans_rubrique: Vec<CleDeLaLigne>,
    /// Les colonnes fixes des lignes de paie d'une carte (`ColonneDeLigne`).
    colonnes_de_ligne: Vec<ColonneDeLigne>,
    natures: Vec<NatureDeLaPage>,
    /// Les parties de chaque case faite de parties (`catalogue::Forme::Parties`), sous la cle de sa case.
    parties: BTreeMap<&'static str, Vec<crate::catalogue::PartieEcrite>>,
    aides: Aides,
}

impl CasesDesCartes {
    /// Ce qui dessine une carte ouverte, depuis le catalogue des rubriques et les referentiels livres.
    pub(crate) fn de(ctx: &Contexte) -> R<CasesDesCartes> {
        // Les listes fixes ou l'on choisit ; celles des fiches viennent avec l'ecran du mois (`choix_des_fiches`).
        let choix = ChoixDesCases {
            transaction: droit::preavis::base()?.transaction.codes.iter().map(|c| Choix { defaut: c.defaut, ..Choix::de(c.code, &c.libelle) }).collect(),
            // Le type d'un preavis, parmi ceux qui se saisissent : un type qui a des dates ouvre les parties du preavis qui
            // ne sont pas de toujours (`catalogue::PARTIES_DU_PREAVIS`).
            preavis: droit::preavis::base()?
                .types_preavis
                .codes
                .iter()
                .filter(|t| t.saisissable)
                .map(|t| Choix {
                    ouvre: t.dates.then(|| crate::catalogue::PARTIES_DU_PREAVIS.iter().filter(|p| !p.toujours).map(|p| p.cle).collect()),
                    ..Choix::de(t.code, &t.libelle)
                })
                .collect(),
        };
    
        // La cle de la rubrique, telle qu'une ligne la saisit : la meme pour toutes, lue sur la premiere qui se saisit.
        let cat = ctx.lu.catalogues()?.au(&ctx.lue_au)?;
        let premiere = cat.iter().find(|r| !r.saisie.is_empty()).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Aucune rubrique ne se saisit.").to_string()))?;
        let cles_sans_rubrique = rubrique_de_la_page(premiere, ctx.entreprise.idcc.dite())?.cles.into_iter().filter(|c| c.cle == engagement::ligne::Cle::Rubrique.nom()).collect();
        Ok(CasesDesCartes {
            choix,
            cles_sans_rubrique,
            colonnes_de_ligne: colonnes_de_ligne(),
            // LES NATURES DE CONTRAT : celles que la compagnie engage (une carte dit toujours la sienne).
            natures: natures()?,
            parties: parties_des_cases(),
            aides: Aides(AIDES),
        })
    }
}

/// La route `etat` : ce que la page montre en s'ouvrant.
pub(crate) fn etat(ctx: &Contexte) -> R<EtatDeLaPage> {
    let configuration = configuration(ctx)?;
    let branchement = compagnie::demo::branchement(&ctx.racine)?;
    let joue = branchement.joue();

    Ok(EtatDeLaPage {
        phrase: dire_la_configuration(&configuration),
        bandeau: BandeauDeLaPage::de(&configuration),
        // L'auteur, au pied de la page (`compagnie::auteur`).
        auteur: compagnie::auteur::auteur(),
        // UNE COMPAGNIE FICTIVE : les envois sont joues (`demo::branchement`).
        simulation: joue,
        // Ce que la boite d'un envoi joue en dit.
        coulisses: joue.then(coulisses_fictives),
        note_fictive: joue.then(encart_fictive),
        // UN ENVOI N'A RIEN A PROUVER : joue (`preuve::verifier_preuve` ne demande rien a une fictive), ou refuse
        // avant toute preuve (une fictive ajoutee) ; la page ne demande alors pas le mot de passe du logiciel.
        envoi_sans_mot_de_passe: joue || branchement.refus().is_some(),
        assistant: crate::assistant::bouton(&ctx.racine),
        // UNE COMPAGNIE CREEE EN DEMO PUIS GARDEE : sa mention, et les mois saisis en demo, ou la page la montre.
        demo: crate::accueil::suppression::mention(&ctx.racine)?,
        // UNE COMPAGNIE VENUE D'UN LOGICIEL PRECEDENT, DONT RIEN N'EST ENCORE REPRIS : la page s'ouvre sur l'import et
        // son guide (`import::guide::commencer_par_l_import`) ; ce qui manque pour demarrer se dit apres lui.
        commencer_par_l_import: import::guide::commencer_par_l_import(&ctx.lu)?,
    })
}

/// L'aide d'une case (`AIDES`), pour une route qui la rend avec un geste ; une cle absente est un defaut du logiciel.
pub(crate) fn aide(cle: &str) -> R<&'static str> {
    AIDES.iter().find(|(k, _)| *k == cle).map(|(_, a)| *a).ok_or_else(|| erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("L'aide « {} » n'existe pas."), cle)))
}

/// Les aides des cases (`AIDES`), rendues comme un dictionnaire dans leur ordre.
#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(transparent)]
struct Aides(#[serde(serialize_with = "socle::ecriture::en_ordre")] &'static [(&'static str, &'static str)]);


/// LA VERSION DU LOGICIEL (`maj-etat`) : l'installee, le depot d'ou l'on recoit, la version
/// prete et ce qu'elle dit (`calcul`, `exigee`), la signature, la version d'avant, et la phrase.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Version {
    courante: compagnie::maj::VersionDuLogiciel,
    depot: compagnie::maj::DepotDesMisesAJour,
    prete: Option<compagnie::maj::VersionDuLogiciel>,
    calcul: Option<String>,
    exigee: Option<String>,
    signee: bool,
    avant: Option<compagnie::maj::VersionDuLogiciel>,
    phrase: Phrase,
}

/// La version du logiciel, ce qui est pret, ce
/// qui est configure. Ne va voir aucun depot.
pub(crate) fn version() -> R<Version> {
    let code = compagnie::maj::dossier_installe()?;
    // La mise a jour est celle de l'INSTALLATION : son reglage (`maj::reglage`), sa version prete (`maj::prete`).
    let inst = code.parent().map(Path::to_path_buf).ok_or_else(|| socle::echec::refus("Le logiciel n'est dans aucune installation."))?;
    let depot = compagnie::maj::reglage(&inst).map_err(|e| e.reclasser(Classe::Illisible))?;
    let prete = compagnie::maj::prete(&inst).map_err(|e| e.reclasser(Classe::Illisible))?;
    let courante_v = compagnie::maj::courante(&code)?;
    let avant = if code.join(".avant").join("donnees").is_dir() { Some(compagnie::maj::courante(&code.join(".avant"))?) } else { None };
    // Une version prete se dit dans la phrase ; sans elle, la phrase n'en dit rien.
    let dite: String = prete.iter().map(|p| format!(" La version {} est prête.", p.version)).collect();
    let (prete, calcul, exigee) = match prete {
        Some(p) => (Some(p.version), Some(p.calcul), Some(p.exigee)),
        None => (None, None, None),
    };
    Ok(Version {
        phrase: socle::phrase!("Version installée : {}.{}", courante_v, dite),
        courante: courante_v,
        // Le depot d'ou l'on recoit : celui qui est pose, sinon celui du moteur (`maj::DEPOT_PAR_DEFAUT`).
        depot: compagnie::maj::depot(depot),
        prete,
        calcul,
        exigee,
        // La cle publique de l'editeur est ecrite dans le moteur (`maj::CLE_PUBLIQUE`) : toujours posee.
        signee: true,
        avant,
    })
}

/// La configuration en une phrase : la compagnie, ses fiches, et ses erreurs s'il y en a.
fn dire_la_configuration(c: &ConfigurationDeLaPage) -> Phrase {
    let nom = match &c.nom {
        Some(n) => n.clone(),
        None => "Compagnie sans nom".to_string(),
    };
    let erreurs: String = c.erreurs.iter().map(|p| format!(" ; {}", p.mots)).collect();
    socle::phrase!(
        "{} : {}, {}{}.",
        nom,
        socle::ecran::compte(c.salaries, "salarié", "salariés"),
        socle::ecran::compte(c.spectacles, "spectacle", "spectacles"),
        erreurs
    )
}

/// LE CIRCUIT D'UN COURRIEL JOUE PAR UNE COMPAGNIE FICTIVE, genre par genre (`circuits` de `courriels-fictifs`) : ce que
/// recoit le destinataire, ses etapes (bulles) et ce que chacune dit (notes), et ce qui se dit en attendant la reponse.
fn circuits_fictifs() -> Circuits {
    Circuits {
        signature: Circuit {
            titre: "Ce que reçoit le salarié",
            bulles: &["Le contrat part", "Il appuie sur « Je signe »", "Le contrat signé lui revient"],
            notes: &[
                "Un courriel par salarié, le contrat en pièce jointe et un bouton « Je signe ».",
                "Le bouton ouvre sa messagerie sur cette réponse toute écrite, avec son code unique : il n'a qu'à l'envoyer. Le logiciel la relève seul, à l'ouverture et avec la veille, et la garde comme preuve.",
                "Dès la signature relevée, le contrat contresigné part tout seul : le seul envoi sans clic du logiciel, puisque le clic est celui du salarié. La pastille du contrat passe au vert.",
            ],
            attente: Some("La signature du salarié fictif arrive une vingtaine de secondes après l'envoi."),
            creee: None,
        },
        fiche: Circuit {
            titre: "Ce que reçoit la personne",
            bulles: &["La demande part", "Elle appuie sur « Remplir ma fiche »", "Sa fiche se crée"],
            notes: &[
                "Un courriel avec un bouton « Remplir ma fiche », et les lignes à recopier dans le texte pour qui ne peut pas ouvrir la page.",
                "Le bouton ouvre une page de puppetpaie.fr, qui ne garde rien : elle y remplit ce qui manque à sa fiche, et « Envoyer » ouvre sa messagerie sur la réponse toute écrite. Seul ce qu'elle sait lui est demandé ; l'emploi reste à l'employeur.",
                "Sa réponse est relevée comme une signature : la fiche salarié se crée avec ce qu'elle a écrit, marquée « à compléter » pour l'emploi. Une réponse illisible laisse la case vide, et le dit.",
            ],
            attente: Some("La réponse de la personne fictive arrive une vingtaine de secondes après l'envoi."),
            creee: Some(["Fiche créée", concat!("Elle est dans ", droit::page!(Salaries), ", avec ce que la personne a écrit ; il reste à choisir son emploi.")]),
        },
        documents: Circuit {
            titre: "Ce que reçoit le salarié",
            bulles: &["Les documents partent"],
            notes: &["Un courriel par salarié, avec ses documents en pièces jointes. L'envoi est noté au journal, et un second envoi le signale avant de repartir."],
            attente: None,
            creee: None,
        },
        courriel: Circuit {
            titre: "Le courriel envoyé",
            bulles: &["Le courriel part"],
            notes: &["Voici le message tel qu'il serait parti. Dans la compagnie fictive, il est écrit dans le dossier courriels-simules/ de la compagnie, et rien ne quitte le poste."],
            attente: None,
            creee: None,
        },
        sans_bouton: "Ce courriel n'a pas de bouton.",
    }
}

/// CE QU'UNE COMPAGNIE FICTIVE NE FAIT PAS, DIT AU LIEU D'ETRE TU (`coulisses` de la route `etat`, pour une fictive) : ce
/// que fait une compagnie reelle (la sauvegarde, `compagnie::sauvegarde` ; la mise a jour, `compagnie::maj`), et l'horloge
/// de la fictive (`horloge`).
fn coulisses_fictives() -> Coulisses {
    Coulisses {
        titre: "Les coulisses de la compagnie fictive",
        sections: [
            ["La sauvegarde", "Pour une compagnie réelle, à l'ouverture puis toutes les vingt minutes quand quelque chose a changé, le dossier de la compagnie (saisies, bulletins, contrats, déclarations, retours, journal) part dans son propre Google Drive. Seul ce qui a changé repart, et rien de ce qui est effacé sur le poste ne l'est dans le Drive. Les mots de passe, eux, ne quittent jamais l'ordinateur. Le logiciel ne voit dans le Drive que ce qu'il y a lui-même créé."],
            ["Les mises à jour", "Au lancement, le logiciel regarde si l'éditeur a publié une nouvelle version. Il la télécharge en arrière-plan, vérifie qu'elle est bien signée par l'éditeur, et l'installe au démarrage suivant, sans rien demander. Une version qui change un calcul de paie le dit en une phrase ; une version marquée « exigée » (une norme DSN qui change) bloque les dépôts réels tant qu'elle n'est pas installée."],
            ["Dans la compagnie fictive", "La sauvegarde ne tourne pas : aucun compte Google n'est lié, rien ne quitte le poste. La mise à jour, elle, est celle du logiciel : elle se fait de la même façon, qu'on ouvre une compagnie fictive ou réelle. Le bandeau dit « À jour » parce que la relève des retours, elle, est jouée."],
            ["L'horloge de la compagnie fictive", "La compagnie vit sans vous. À chaque ouverture, ce qui tombait depuis votre dernier passage a été fait par un administrateur fictif, chaque geste à sa date limite : le 1er du mois, le mois s'écrit ; le jour d'une embauche, sa DPAE part et son contrat revient signé ; le 15, la DSN du mois précédent part, puis les documents aux salariés ; fin janvier, l'année passée se clôt. Avant la date limite, c'est à vous : faites la DPAE deux jours avant, ou la DSN le 14, et l'horloge ne la refera pas. Ajoutez ou retirez un contrat : à votre retour, le mois est réécrit et tout est à jour."],
        ],
    }
}

/// Le circuit d'un genre de courriel joue : ce que recoit le destinataire, ses etapes, ce qu'elles disent, et ce qui se
/// dit en attendant la reponse et une fois la fiche creee.
#[derive(Debug, Clone, serde::Serialize)]
struct Circuit {
    titre: &'static str,
    bulles: &'static [&'static str],
    notes: &'static [&'static str],
    #[serde(skip_serializing_if = "Option::is_none")]
    attente: Option<&'static str>,
    /// Une fois la fiche créée : son titre, puis ce qu'on en dit.
    #[serde(skip_serializing_if = "Option::is_none")]
    creee: Option<[&'static str; 2]>,
}

/// Les circuits des courriels joues, genre par genre, et ce qu'on dit d'un courriel sans bouton.
#[derive(Debug, Clone, serde::Serialize)]
struct Circuits {
    signature: Circuit,
    fiche: Circuit,
    documents: Circuit,
    courriel: Circuit,
    sans_bouton: &'static str,
}

/// Les coulisses d'une compagnie fictive : un titre, et ses sections (titre, texte).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Coulisses {
    titre: &'static str,
    sections: [[&'static str; 2]; 4],
}

/// LES COURRIELS JOUES (`courriels-fictifs`), tels que la page les montre : sa phrase, les courriels et le dernier lu,
/// l'intro, le circuit de chaque genre et la phrase de chaque courriel.
#[derive(Debug, Clone, serde::Serialize)]
struct CourrielsFictifs {
    phrase: Phrase,
    courriels: Vec<envois::simulation_courriels::CourrielJoue>,
    dernier: Option<String>,
    intro: String,
    circuits: Circuits,
    phrases: Vec<String>,
}

/// La route `courriels-fictifs`.
fn courriels_fictifs(ctx: &Contexte, charge: &crate::simulation_courriels::ChargeCourrielsFictifs) -> R<CourrielsFictifs> {
    let joues = crate::simulation_courriels::courriels_fictifs(ctx, charge)?;
    let phrases: Vec<String> = joues
        .courriels
        .iter()
        .map(|m| match &m.sujet {
            Some(sujet) => format!("{} → {} : {}", m.de, m.a, sujet),
            None => format!("{} → {}", m.de, m.a),
        })
        .collect();
    // Ce que la fenetre d'une compagnie fictive en dit : combien sont joues, et le circuit de chaque genre.
    let n = phrases.len();
    let s = if n > 1 { "s" } else { "" };
    Ok(CourrielsFictifs {
        phrase: socle::phrase!("Courriels simulés : {}.", n),
        courriels: joues.courriels,
        dernier: joues.dernier,
        intro: format!("{} courriel{} joué{} — rien n'a quitté le poste.{}", n, s, s, if n > 1 { " Chacun reçoit les siens :" } else { "" }),
        circuits: circuits_fictifs(),
        phrases,
    })
}
