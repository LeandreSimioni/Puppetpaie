//! DEPOSER UNE DSN OU UNE DPAE : tout ce que `moteur` verifie avant que le depot parte (`envois::depot_acte`), la preuve
//! et le secret de l'organisme pris aux portes de l'acte reel (`compagnie::preuve`), et les suites qu'il fait ensuite
//! (`suites::faire`).
//!
//! DEPOSER EST L'UN DES RARES GESTES DU LOGICIEL QUI ENGAGENT L'EMPLOYEUR -- jusqu'a des ordres de
//! telepaiement reellement preleves. L'ordre est donc toujours le meme, et c'est le moteur qui le tient (jamais
//! la page) : ouvrir la porte du depot (`Branchement::ouvrir_le_depot` : la branche, et pour le monde le jour reel de
//! la machine) ; lire le fichier ; verifier que le mode demande colle a ce qu'il code (un
//! fichier `02` depose << pour voir >> EST une declaration) ; exiger la preuve (le mot de passe du logiciel, retape au
//! moment de l'acte) ; exiger la REPETITION (ce contenu exact est deja passe en test, ou un motif ECRIT) ; seulement
//! alors chercher le secret de l'organisme ; deposer ; NOTER, quoi qu'il arrive -- succes comme echec.
//!
//! Le secret de l'organisme ne sort pas d'ici que pour le client (`releve_retours::Client`) : il n'est ni
//! journalise, ni affiche, ni renvoye. Un depot de test ne part jamais avec la nature `02` ni l'indicateur
//! `120` : la bascule se fait en memoire (`depot::basculer_*`), jamais sur le disque.
//!
//! Le SIMULATEUR (`bridage::branchement`) joue le depot -- un flux `FICTIF-...` -- et rien ne quitte le poste ;
//! le reste (repetition, journal) se deroule comme en vrai.

use droit::fiche::{Lue as _, Nic};
use engagement::variables::VariablesDeLaCompagnie;
use socle::echec::Classe;
use std::path::Path;

use droit::contexte::Contexte;
use declarations::dsn_ecrite::TraceDeLaDsn;
use droit::natures::NumeroDOrdre;
use envois::depot;
use envois::etats;
use socle::echec::R;
use socle::echec::erreur;
use envois::releve_retours::{Client, EnvironnementNetEntreprises};
use envois::suites::Suites;
use documents::Acte;
use envois::journal::{EmbaucheDeclaree, Ligne, Ouverture, Version};
use droit::contexte::IdSalarie;
use engagement::numeros::NumeroContrat;
use socle::fichiers::{Empreinte, NomDeFichier};
use socle::mode::Mode;
use socle::mois::Mois;

pub use envois::depot_acte::DepotFait;
use socle::echec::Echec;
use compagnie::preuve::{motdepasse_organisme, verifier_preuve, Preuve};
use crate::guichet::{self, Lieu, Pas};

/// UN REFUS DE DEPOT QUI PORTE OU EN EST CE QUI LE REFUSE (la DSN du mois, le test du fichier) : sa phrase, et l'etat a
/// part (`routes::enveloppe::APart`, case `etat`).
#[track_caller]
fn avec_etat<T: serde::Serialize + Clone + Send + Sync + 'static>(classe: Classe, message: impl Into<String>, etat: &T) -> Echec {
    /// Ce que le refus porte a part : l'etat.
    #[derive(serde::Serialize)]
    struct Etat<T> {
        etat: T,
    }
    Echec { a_part: Some(socle::echec::APart::forme(Etat { etat: etat.clone() })), ..erreur(classe, message) }
}

// -------------------------------------------------------- la repetition avant l'irreversible

/// Le refus, ecrit pour qu'on sache quoi faire dans la minute, a l'ecran comme par `moteur route` : un test qui a RATE se
/// corrige, un test PERIME se refait, une absence de test se fait, par la route `deposer` sans `reel`.
fn phrase_repetition(quoi: &str, etat: &etats::Repetition) -> String {
    let acte = if quoi == "dsn" { "la DSN" } else { "la DPAE" };
    let quand = |l: &envois::journal::Ligne| l.quand().dit();
    let situation = if let Some(c) = &etat.conforme {
        format!(
            "Ce contenu est parti en test le {}, et son compte rendu n'est pas encore arrivé : l'accusé d'enregistrement dit que l'envoi est reçu, pas qu'il est conforme. Relevez les retours, puis envoyez le réel.",
            quand(c)
        )
    } else if let Some(l) = etat.ratees.last() {
        format!(
            "Ce contenu a été essayé en test le {}, et l'essai a échoué : {}. C'est cela qu'il faut corriger, puis le déposer de nouveau en test.",
            quand(l),
            etats::pourquoi_rate(l)
        )
    } else if let Some(l) = etat.perimees.last() {
        format!("Un fichier du même nom a été essayé en test le {}, mais son contenu a changé depuis : déposez d'abord ce fichier en test.", quand(l))
    } else {
        "Ce contenu n'a jamais été déposé en test : déposez d'abord ce fichier en test.".to_string()
    };
    format!(
        "Dépôt réel de {} refusé : rien n'est parti. {} Si le service de test est indisponible et que l'échéance ne peut pas attendre, le réel part avec un motif écrit (contournement), noté au journal des dépôts.",
        acte, situation
    )
}

/// Leve tant que ce contenu n'a pas ete repete ; rend ce qu'il faut noter. LA SORTIE
/// DE SECOURS EST VOULUE, et elle est tracee : un motif ECRIT (dix caracteres au moins) passe outre ; ce
/// qu'on refuse, c'est le contournement SILENCIEUX.
fn exiger_repetition(lignes: &[Ligne], quoi: Acte, chemin: &Path, contournement: &str) -> R<Ouverture> {
    let octets = socle::fichiers::octets(chemin).map_err(|e| socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque))?;
    let nom = NomDeFichier::du(chemin)?;
    let etat = etats::repetition(lignes, quoi, &Empreinte::des_octets(&octets).courte(), &nom);
    // UN REEL NE PART QUE SUR LE BILAN LU DE SON TEST : l'accuse d'enregistrement dit
    // « envoi recu », pas « conforme » (regle 5). Pour une DSN, c'est le bilan de nature 11 du test, qui arrive « en
    // general dans les dix minutes » (la reponse du point de depot). Pour une DPAE, le bilan 11 ou le certificat 41 :
    // celui d'un test revient bel et bien (constate sur des DPAE de test : le certificat 41 les dit enregistrees,
    // code 99).
    if let Some(l) = etat.test_conforme() {
        return Ok(Ouverture { test: Some(l.quand().to_string()), flux: etat.flux_conforme(), empreinte: etat.empreinte.clone(), compte_rendu: etat.compte_rendu, contournement: None });
    }
    let raison = contournement.trim();
    if !raison.is_empty() {
        if raison.chars().count() < 10 {
            return Err(erreur(
                Classe::Refuse,
                "Déposer sans répétition demande un motif écrit : ce qui empêchait le test, en une phrase, qu'on relira le jour où ce dépôt posera question. Rien n'est parti.",
            ));
        }
        return Ok(Ouverture { test: None, flux: None, empreinte: etat.empreinte.clone(), compte_rendu: None, contournement: Some(raison.to_string()) });
    }
    Err(avec_etat(Classe::RepetitionManquante, phrase_repetition(quoi.nom(), &etat), &etat))
}

/// LES ENGAGEMENTS QU'UN SIGNALEMENT COUVRE : un signalement porte un individu, un contrat, un evenement
/// (`signalement`) ; l'engagement du mois de son evenement dont il cite le numero (S21.G00.40.009) sous le matricule de
/// son individu (S21.G00.30.019), a sa version (`journal::versions_du_mois`). Le numero seul ne suffit pas : il est unique
/// pour un individu, pas pour la compagnie (CCH-12, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`) ; le
/// matricule est celui d'une seule fiche (`fiches::ecriture`) au jour ou le signalement la lit, et il se relit ici comme
/// il s'est ecrit (`MatriculesEcrits`). Un contrat cite que plus aucun engagement valide du mois ne porte refuse : rien ne
/// part, sinon le contrat ne serait pas note parti (`Departs`) et son numero se perdrait (regle 4).
fn versions_du_signalement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, trace: &TraceDeLaDsn, octets: &[u8]) -> R<Vec<Version>> {
    let mois = trace.mois();
    let d = declarations::dsn_lue::lire(octets, None)?;
    // Chaque contrat cite, sous le matricule de son individu : un individu sans matricule est un defaut du logiciel.
    let mut cites: Vec<(&droit::fiche::Matricule, &NumeroContrat)> = Vec::new();
    for c in &d.contrats {
        let Some(numero) = &c.numero else { continue };
        let m = d.individus.get(c.individu).and_then(|i| i.code_salarie.as_ref()).ok_or_else(|| {
            erreur(
                Classe::DefautDuLogiciel,
                format!("Défaut du logiciel : le signalement cite le contrat {} sans le matricule de son salarié (S21.G00.30.019) : le signaler au développeur.", numero),
            )
        })?;
        cites.push((m, numero));
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let ecrits = MatriculesEcrits::du_signalement(ctx, compagnie, trace, &cites, &departs)?;
    let cite = |cle: &IdSalarie, numero: &NumeroContrat| ecrits.de(cle, numero).is_some_and(|m| cites.iter().any(|(c, n)| *n == numero && *c == m));
    let versions = envois::journal::versions_du_mois(ctx, compagnie, mois, &departs, |cle, numero, _| cite(cle, numero))?;
    if let Some((m, n)) = cites.iter().find(|(m, n)| !versions.iter().any(|v| v.numero == **n && ecrits.de(&v.salarie, &v.numero) == Some(*m))) {
        return Err(erreur(
            Classe::Refuse,
            format!(
                "Le signalement cite le contrat {} du salarié de matricule {}, et aucun contrat validé de {} ne le porte : l'engagement a été retiré, ou son numéro ou le matricule a changé depuis qu'il est écrit. Refaites le signalement. Rien n'est parti.",
                n,
                m,
                mois.libelle(socle::mois::Graphie::Accentuee)
            ),
        ));
    }
    Ok(versions)
}

/// LE MATRICULE (S21.G00.30.019) SOUS LEQUEL UN SIGNALEMENT ECRIT LE SALARIE DE CHAQUE CONTRAT, relu par la meme lecture
/// que celle qui l'ecrit, et pas sur la fiche d'aujourd'hui : un matricule change apres l'evenement ne fait pas refuser
/// un signalement qui, refait, l'ecrirait de meme. Un arret et une reprise lisent la fiche au dernier jour travaille
/// qu'ils declarent (`declarations::signalement::generer`, `ctx.au` ; c'est l'evenement de leur trace, S21.G00.60.002) ;
/// une fin de contrat et un amorcage, la fiche de la paie validee du contrat (`declarations::fctu::generer`,
/// `declarations::amorcage::generer` : `paie.salarie`).
enum MatriculesEcrits {
    /// Les fiches au jour que le signalement lit.
    DuJour(Contexte),
    /// Le matricule de la paie validee de chaque contrat cite : la cle du salarie, le numero du contrat.
    DesPaies(Vec<(IdSalarie, NumeroContrat, droit::fiche::Matricule)>),
}

impl MatriculesEcrits {
    fn du_signalement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, trace: &TraceDeLaDsn, cites: &[(&droit::fiche::Matricule, &NumeroContrat)], departs: &engagement::departs::Departs) -> R<MatriculesEcrits> {
        use droit::nature_declaration::NatureDeLaDeclaration as N;
        match trace.nature {
            N::SignalementArret | N::SignalementReprise => {
                let jour = trace.evenement().ok_or_else(|| {
                    erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : la trace d'un signalement d'arrêt ou de reprise ne dit pas son dernier jour travaillé (S21.G00.60.002) : le signaler au développeur.")
                })?;
                Ok(MatriculesEcrits::DuJour(ctx.au(&jour)?))
            }
            N::SignalementFinDeContrat | N::SignalementAmorcage => {
                let numero_cite = |v: &engagement::etats::Valide| v.objet().brut.saisie.carte.numero.as_ref().is_some_and(|n| cites.iter().any(|(_, c)| *c == n));
                // Aucune paie validee : aucun contrat cite ne se retrouve, et le depot le refuse en le nommant.
                let paies = match engagement::etats::validees_du_mois_parmi(ctx, compagnie, trace.mois(), departs, &numero_cite)? {
                    Some((_, p)) => p,
                    None => Vec::new(),
                };
                Ok(MatriculesEcrits::DesPaies(
                    paies
                        .into_iter()
                        .filter_map(|p| Some((p.engagement.salarie.clone(), p.engagement.numero.clone()?, p.salarie.fiche.code_salarie.dite()?.clone())))
                        .collect(),
                ))
            }
            N::Mensuelle | N::Substitution | N::SignalementDpae => Err(erreur(
                Classe::DefautDuLogiciel,
                format!("Défaut du logiciel : une déclaration de nature {} se dépose comme un signalement : le signaler au développeur.", trace.nature.code()),
            )),
        }
    }

    /// Le matricule sous lequel le signalement ecrit le salarie `cle` de son contrat `numero`.
    fn de(&self, cle: &IdSalarie, numero: &NumeroContrat) -> Option<&droit::fiche::Matricule> {
        match self {
            MatriculesEcrits::DuJour(au) => au.salaries.get(cle).and_then(|s| s.code_salarie.dite()),
            MatriculesEcrits::DesPaies(v) => v.iter().find(|(c, n, _)| c == cle && n == numero).map(|(_, _, m)| m),
        }
    }
}

/// La derniere porte -- une copie de developpement ne declare rien en reel.
fn refuser_si_copie(ctx: &Contexte, quoi: &str) -> R<()> {
    if ctx.racine.join("COPIE-DE-DEVELOPPEMENT.json").is_file() {
        return Err(erreur(
            Classe::Refuse,
            format!("Copie de developpement : {} ne part jamais d'ici. Les essais se font en test ; pour le faire en vrai, ouvrir la vraie compagnie.", quoi),
        ));
    }
    Ok(())
}

// ------------------------------------------------------------------------ la DSN

/// CE QUE LE MOTEUR A MIS DANS LA DSN `chemin` (`pieces_ecrites::trace_de_la_dsn`) : sa nature, son envoi, son type,
/// son ordre, ce qu'elle declare, sa constitution et son etablissement. La date de constitution (S20.G00.05.007) est
/// obligatoire pour toute nature de declaration (norme DSN,
/// `atelier/reference/norme-dsn/dsn-note-differentielle-ct-2026.1.2-vers-2027.1.2-20251224.txt`, l. 4838 :
/// « S20.G00.05.007 Date de constitution du fichier O O O O O O O ») : un fichier dont l'en-tete ne dit pas tout ne part
/// pas.
pub(crate) fn trace_a_deposer(ctx: &Contexte, chemin: &Path) -> R<TraceDeLaDsn> {
    match compagnie::pieces_ecrites::trace_de_la_dsn(&ctx.racine, chemin)? {
        Some(t) => Ok(t),
        None => Err(erreur(
            Classe::Illisible,
            format!(
                "{} ne dit pas, dans son en-tête, sa nature, son envoi, son type, son numéro d'ordre, ce qu'il déclare, sa date de constitution et son établissement : il ne part pas. Refaire la DSN. Rien n'est parti.",
                NomDeFichier::du(chemin)?
            ),
        )),
    }
}

/// `prochain_ordre_de_test` : l'ordre a donner au prochain essai de ce mois, ou `None` pour le premier (il part en
/// normale, a l'ordre du fichier). Les suivants partent en annule-et-remplace, au-dessus de ce que la base d'essai
/// connait, d'apres deux sources : ce que la plate-forme a dit, relevee au moment du depot (`releve::relever_avant_l_ordre`)
/// puis lue dans les bilans archives pour le mois de constitution du fichier (`ordre_signalements::dernier_ordre_des_mensuelles` :
/// les essais faits ailleurs sous le meme SIREN comptent) ; et le journal, pour l'essai dont le bilan n'est pas encore
/// arrive : l'ordre auquel chaque essai est parti (`ordre_test`, sinon celui du fichier). Une mensuelle du mois deja
/// acceptee dans la base d'essai fait partir l'essai en annule-et-remplace. Trop grand ne coute rien ; trop petit,
/// c'est B1-208-11. `constitution` : le mois de constitution du fichier (`AAAA-MM`, S20.G00.05.007).
fn prochain_ordre_de_test(ctx: &Contexte, le_mois: Mois, nic: Option<&Nic>, constitution: Mois) -> R<Option<NumeroDOrdre>> {
    let du_mois = envois::journal::lire(&ctx.racine, Some(Acte::Dsn), Some(le_mois), Some(Mode::Test)).map_err(|m| m.reclasser(Classe::Disque))?;
    let essais: Vec<&Ligne> = etats::de_l_etablissement(&du_mois, nic, ctx.entreprise.nic_principal()).into_iter().filter(|l| !l.signalement()).collect();
    let vues = envois::ordre_signalements::dernier_ordre_des_mensuelles(&ctx.racine, &envois::ordre_signalements::siren_de(ctx)?, Mode::Test, constitution, le_mois)?;
    if essais.is_empty() && !vues.du_mois_acceptee {
        return Ok(None);
    }
    let du_journal = essais.iter().filter_map(|l| l.dsn()).filter_map(|e| e.detail.ordre_test.or(e.detail.ordre)).max();
    NumeroDOrdre::suivant(du_journal.max(vues.ordre)).map(Some)
}

/// Le garde-fou du depot REEL d'une mensuelle, ecrit depuis la
/// norme. `Ok(true)` : un annule-et-remplace en regle (rien a forcer) ; `Ok(false)` : une premiere DSN ou une
/// normale (`DsnDejaDeposee` tranche) ; un refus sinon.
fn verifier_depot_remplacement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, le_mois: Mois, a: &TraceDeLaDsn, nic: Option<&Nic>) -> R<bool> {
    let mois = &le_mois.to_string();
    let mut m = crate::etapes::Moteur::nouveau(ctx, compagnie);
    let faits = m.depots_reels(le_mois, nic)?;
    let dernier = m.dernier_ordre(le_mois, &faits)?;
    if !a.type_declaration.remplace() {
        return Ok(false);
    }
    // CE QUE LA PLATE-FORME A VU EN REEL au mois de constitution du fichier, lu en silence dans les bilans archives
    // (`ordre_signalements::dernier_ordre_des_mensuelles`) : une mensuelle reelle envoyee d'un autre poste compte, comme
    // a la production (`depart::forme_a_produire`).
    let constitution = a.constitution.mois_civil();
    let vues = envois::ordre_signalements::dernier_ordre_des_mensuelles(&ctx.racine, &envois::ordre_signalements::siren_de(ctx)?, Mode::Reel, constitution, le_mois)?;
    // Ce qu'elle remplace : le dernier ordre reel connu, ou une mensuelle du mois acceptee dont aucun ordre n'est vu.
    let remplacee = match (dernier, vues.ordre) {
        (Some(d), o) => Some(Some(o.into_iter().fold(d, Ord::max))),
        (None, Some(o)) if o >= NumeroDOrdre::PREMIER || vues.du_mois_acceptee => Some(Some(o)),
        (None, None) if vues.du_mois_acceptee => Some(None),
        (None, Some(_)) | (None, None) => None,
    };
    // Aucune DSN reelle du mois avant elle : une premiere, rien ne se remplace.
    let en_regle = |dernier| -> R<bool> { remplacement_en_regle(&mut m, le_mois, a, mois, dernier) };
    Ok(remplacee.map(en_regle).transpose()?.is_some_and(|oui| oui))
}

/// L'annule-et-remplace `a` du mois `le_mois` remplace la DSN reelle d'ordre `dernier` (aucun : une mensuelle acceptee
/// dont aucun bilan ne dit l'ordre) : dans le delai, a un ordre superieur.
fn remplacement_en_regle(m: &mut crate::etapes::Moteur, le_mois: Mois, a: &TraceDeLaDsn, mois: &str, dernier: Option<NumeroDOrdre>) -> R<bool> {
    m.refuser_si_hors_delai(le_mois)?;
    let ordre = a.ordre;
    if let Some(dernier) = dernier.filter(|d| ordre <= *d) {
        return Err(erreur(
            Classe::OrdreTropPetit,
            format!(
                "Cet annule-et-remplace porte l'ordre {}, et la derniere DSN reelle connue pour {} (journal et bilans de la plate-forme) l'ordre {} : la plate-forme n'integre pas un rang inferieur ou egal (cahier technique DSN, p. 15 ; B1-208-11). Refaire la DSN du mois : elle partira a l'ordre {}. Rien n'est parti.",
                ordre,
                mois,
                dernier,
                NumeroDOrdre::suivant(Some(dernier))?
            ),
        ));
    }
    Ok(true)
}

/// CE QUI PART D'UN DEPOT REEL (`envois_en_fond::partir`) : `quoi`, a sa place `place`, et le depot du fichier `chemin`,
/// rouvert s'il n'est pas alle au bout ; le fichier s'y designe par le chemin absolu de celui qui part : une charge de
/// `deposer` lit un chemin absolu tel quel (`depots::resoudre`), quel que soit le dossier d'ou l'on a ouvert la compagnie.
fn ce_qui_part(chemin: &Path, sorte: crate::depots::Quoi, place: crate::envois_en_fond::PlaceDeLEnvoi, quoi: String) -> R<crate::envois_en_fond::EnvoiQuiPart> {
    let d = crate::depots::Designation { quoi: sorte, ..crate::depots::Designation::du_fichier(compagnie::installation::absolu(chemin)?) };
    Ok(crate::envois_en_fond::EnvoiQuiPart { quoi, place, refaire: Some(crate::etapes::refaire_le_depot(d)), avertissements: Vec::new() })
}

/// Depose une DSN. La seule sortie du moteur qui declare quelque chose. `fichier` est deja resolu (`depots::designee`,
/// ou le chemin que le moteur vient d'ecrire) : il se lit tel quel.
///
/// L'ORDRE COMPTE : 1. lire le fichier, apres ses deux controles (`depot::lire_ce_qui_part`) ; 2. verifier que le mode demande colle a la nature codee dedans ;
/// 3. exiger la preuve (reel) ; 4. exiger la REPETITION (reel, `contournement` pour la sortie de secours) ;
/// 5. seulement alors chercher le secret de l'organisme ; 6. deposer ; 7. NOTER, quoi qu'il arrive.
///
/// POSTER, PUIS AGRAFER (`guichet`) : le mot de passe d'un reel se tape d'abord, hors de toute marche ; la preparation
/// ecrit la lettre (`envois::depot_acte::lettre_dsn`), le transport la porte, le recu s'agrafe a la copie
/// (`envois::depot_acte::agrafer`), puis les suites se font sur la compagnie relue.
pub(crate) fn deposer_dsn<L: Lieu>(lieu: &L, fichier: &Path, mode: Mode, preuve: Option<&Preuve>, qui: &str, forcer: bool, contournement: &str) -> R<Pas<DepotFait, L>> {
    deposer_dsn_dans(lieu, fichier, mode, preuve, qui, EnvironnementNetEntreprises::Production, forcer, contournement)
}

/// `deposer_dsn` avec l'ENVIRONNEMENT du point de depot (`production` ou `editeur`), que seul l'outil de l'atelier
/// choisit (`atelier::commandes::outils::depot_dsn`). La plate-forme de l'editeur est une plate-forme d'ESSAI :
/// un depot REEL n'y a pas de sens et reste refuse ici, car le journal le noterait comme une declaration partie.
#[allow(clippy::too_many_arguments)]
pub fn deposer_dsn_dans<L: Lieu>(lieu: &L, fichier: &Path, mode: Mode, preuve: Option<&Preuve>, qui: &str, environnement: EnvironnementNetEntreprises, forcer: bool, contournement: &str) -> R<Pas<DepotFait, L>> {
    let ctx = lieu.ctx();
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.racine);
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    let porte = branchement.ouvrir_le_depot(Acte::Dsn)?;
    if mode == Mode::Reel && environnement != EnvironnementNetEntreprises::Production {
        return Err(erreur(
            Classe::Refuse,
            format!("L'environnement '{}' est la plate-forme d'essai de l'editeur : rien n'y est declare. Un depot REEL ne part que sur 'production' ; pour essayer, un depot de test. Rien n'est parti.", environnement),
        ));
    }
    let chemin = fichier.to_path_buf();
    let octets = crate::depots::lire_octets(&chemin)?;
    // CE QUI PART, tel que les octets le disent : le mode qu'ils codent, l'identite de l'emetteur, et le contenu que la
    // ligne du journal en retient (versements, salaries, PAS : `envois::depot_acte::deposer_dsn`) ; son en-tete, la
    // ligne le prend a la trace.
    let envoye = depot::lire_ce_qui_part(&octets)?;
    // 2. le mode contre le fichier ; `presence_prouvee` : c'est ICI qu'on la prouve, jamais le transport.
    depot::verifier(&envoye, mode, true)?;
    // CE QUE LE MOTEUR Y A MIS (`trace_a_deposer`) : LE MOIS QU'IL DECLARE ; un signalement se date par son evenement, sa
    // ligne par le mois de ce jour.
    let trace = trace_a_deposer(ctx, &chemin)?;
    let le_mois = trace.mois();
    let evenement = trace.evenement();
    // UNE COMPAGNIE D'ESSAI ne depose que ce qu'elle a ecrit sous SON identite : les DSN copiees de la fictive portent le
    // SIREN de la fictive, que le compte net-entreprises ne declare pas. Le refus ne cite aucun des deux numeros.
    if compagnie::essai::est_essai(&ctx.racine)? && envoye.emetteur.as_deref() != ctx.entreprise.siren.portee() {
        return Err(erreur(
            Classe::Refuse,
            "Compagnie d'essai : ce fichier ne porte pas le SIREN de la compagnie (il a ete ecrit sous une autre identite : celle de la compagnie fictive, avant le montage, ou une identite d'avant). Déposer ici la DSN du mois, qui s'y fabrique. Rien n'est parti.",
        ));
    }
    let nic: Option<&Nic> = Some(&trace.etablissement);
    let lignes = envois::journal::lu(&ctx.racine).map(|j| j.lignes)?;

    let (mut forme, mut repetition) = (String::new(), None);
    // UN SIGNALEMENT REEL PART A UN ORDRE QUE PERSONNE N'A ENCORE PRIS : la sequence ne se remet jamais a zero
    // (cahier technique DSN, p. 136), et la plate-forme n'accepte pas un second signalement normal au meme ordre
    // (p. 14). Deux signalements ecrits avant que le premier parte portent le meme : le second se refait. Refuse
    // avant la preuve : aucun mot de passe n'y change rien.
    if mode == Mode::Reel && trace.est_signalement() {
        let dernier = envois::journal::dernier_ordre_des_signalements(&ctx.racine)?;
        let ordre = trace.ordre;
        if let Some(dernier) = dernier.filter(|d| ordre <= *d) {
            return Err(erreur(
                Classe::Refuse,
                format!(
                    "Ce signalement porte l'ordre {}, et un signalement est déjà parti à l'ordre {} : le numéro d'ordre d'un signalement ne se remet jamais à zéro et ne se prend pas deux fois (cahier technique DSN, p. 136 et 14). Refaire le signalement : il partira à l'ordre {}. Rien n'est parti.",
                    ordre,
                    dernier,
                    NumeroDOrdre::suivant(Some(dernier))?
                ),
            ));
        }
    }
    // UNE DSN MENSUELLE REELLE DIT CE QU'ELLE CORRIGE : sa fabrication l'a note (`pieces_ecrites::versions_portees_de`). Un fichier
    // que le moteur n'a pas ecrit ne le dit pas, et ce qu'il corrige ne se devine pas (regle 1).
    if mode == Mode::Reel && !trace.est_signalement() && compagnie::pieces_ecrites::versions_portees_de(&ctx.racine, &chemin)?.is_none() {
        return Err(erreur(
            Classe::Refuse,
            format!(
                "{} n'a pas été écrite par le logiciel : ce qu'elle corrige des mois passés ne se lit pas. Rien n'est parti. Déposer la DSN du mois par « Déposer la DSN… » : elle s'écrit alors ici.",
                NomDeFichier::du(&chemin)?
            ),
        ));
    }
    if mode == Mode::Reel {
        let demande = crate::coffre::demande(&ctx.racine, &crate::depots::geste_dsn(trace.nature, le_mois, evenement))?;
        if compagnie::preuve::a_taper(ctx, preuve)? {
            let (fichier, qui, contournement) = (chemin.clone(), qui.to_string(), contournement.to_string());
            return Ok(Pas::taper(ctx.racine.clone(), demande, move |l: &L, m| {
                let preuve = Preuve::du_mot_de_passe(Some(m.map_err(|e| e.reclasser(Classe::PreuveInsuffisante))?));
                deposer_dsn_dans(l, &fichier, mode, Some(&preuve), &qui, environnement, forcer, &contournement)
            }));
        }
        forme = verifier_preuve(ctx, preuve, &demande)?;
        // PAS DEUX FOIS SANS LE VOULOIR. Une DSN reelle deja partie pour ce mois, et pas refusee, ne repart pas.
        // UN SIGNALEMENT N'EST PAS CONCERNE : plusieurs peuvent partir le meme mois.
        if !trace.est_signalement() {
            let etat_mois = compagnie::etat_dsn::du_mois(ctx, le_mois, nic)?;
            // L'ANNULE-ET-REMPLACE EN REGLE PART SANS QU'ON FORCE RIEN (ses gardes passent toujours).
            let remplace = verifier_depot_remplacement(ctx, compagnie, le_mois, &trace, nic)?;
            if etat_mois.partie() && !remplace && !forcer {
                return Err(avec_etat(
                    Classe::DsnDejaDeposee,
                    format!(
                        "{}{}. Rien n'est parti : la plate-forme n'accepte pas une seconde DSN normale pour le même mois (cahier technique DSN §1.4.3.2). Pour corriger, refaites la DSN du mois : elle sortira en annule-et-remplace.",
                        socle::texte::capitaliser(&le_mois.libelle(socle::mois::Graphie::Accentuee)),
                        etat_mois.phrase.iter().map(|p| format!(" : {}", p)).collect::<String>()
                    ),
                    &etat_mois,
                ));
            }
        }
        // LA PAIE A CHANGE DEPUIS L'ECRITURE : le fichier est peut-etre conforme a son test, il ne
        // declare plus la paie.
        let change = if trace.est_signalement() {
            None
        } else {
            crate::etapes::Moteur::nouveau(ctx, compagnie).paie_changee_depuis_l_ecriture(le_mois, &chemin)?
        };
        if let Some(c) = change {
            return Err(erreur(
                Classe::Refuse,
                format!(
                    "{} : {}. Rien n'est parti. Réécrire le mois, déposer la nouvelle DSN en test, puis l'envoyer.",
                    NomDeFichier::du(&chemin)?,
                    c
                ),
            ));
        }
        // Et la repetition, en DERNIER des garde-fous.
        repetition = Some(exiger_repetition(&lignes, Acte::Dsn, &chemin, contournement)?);
    }

    let joue = branchement.joue();
    let mut mdp: Option<socle::secret::Secret> = None;
    if !joue {
        mdp = motdepasse_organisme(ctx, "net-entreprises", preuve.and_then(|p| p.motdepasse.as_ref()))?;
    }
    if mode == Mode::Reel && !joue {
        refuser_si_copie(ctx, "une DSN reelle")?;
    }

    // LA PAIE DECLAREE : la version de chaque engagement que la DSN emporte -- pour la mensuelle, ceux du mois qui relevent
    // de son etablissement (S21.G00.11.001 ; une paie qui change ensuite appelle un annule-et-remplace,
    // `engagement::etats::a_refaire`) ; pour un signalement, celui dont il cite le contrat (S21.G00.40.009) dans le mois
    // de son evenement.
    let versions = if trace.est_signalement() {
        versions_du_signalement(ctx, compagnie, &trace, &octets)?
    } else {
        let nic = trace.etablissement.clone();
        // Un etablissement qui ne se lit pas refuse le depot : la premiere faute, rendue apres la lecture.
        let faute: std::cell::RefCell<Option<Echec>> = std::cell::RefCell::new(None);
        let garder = |_: &IdSalarie, _: &NumeroContrat, e: &engagement::stock::Ecrit| match crate::etapes::nic_de_l_engagement_ecrit(ctx, e) {
            Ok(n) => n.as_ref() == Some(&nic),
            Err(x) => {
                faute.borrow_mut().get_or_insert(x);
                false
            }
        };
        let mut v = envois::journal::versions_du_mois(ctx, compagnie, le_mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?, garder)?;
        if let Some(x) = faute.into_inner() {
            return Err(x);
        }
        // Et ce qu'elle corrige des mois passes, tel que sa fabrication l'a note : un fichier qui part tel qu'il a ete
        // ecrit emporte ce qu'il porte, pas ce qu'une DSN fabriquee aujourd'hui porterait (regle 4). Un essai d'un
        // fichier que le moteur n'a pas ecrit n'emporte rien ; en reel, il est refuse plus haut.
        if let Some(portees) = compagnie::pieces_ecrites::versions_portees_de(&ctx.racine, &chemin)? {
            v.extend(portees);
        }
        v
    };

    // UN ESSAI DE PLUS SUR UN MOIS DEJA ESSAYE part en annule-et-remplace, a l'ordre suivant : la base de test
    // garde les essais. JAMAIS PLUS BAS QUE L'ORDRE DU FICHIER. LA PLATE-FORME FAIT FOI : elle est relevee avant que
    // l'ordre se lise dans les bilans (`releve::relever_avant_l_ordre`), comme pour un signalement ; un essai fait
    // ailleurs sous le meme SIRET compte alors. Les suites de la releve se font avec celles du depot, quoi qu'il arrive.
    let mut suites = Suites::default();
    let essai_de_mensuelle = mode == Mode::Test && !trace.est_signalement();
    // CE QUE L'ORDRE LIT (`prochain_ordre_de_test`) : les bilans recus au mois de constitution, et une mensuelle du mois
    // declare acceptee, dont le bilan a pu arriver des le premier jour de ce mois ; la releve prend les bilans depuis
    // le premier des deux.
    let constitution = if essai_de_mensuelle { Some(trace.constitution.mois_civil()) } else { None };
    let pas_lue = match constitution {
        Some(c) => crate::gestes::releve::relever_avant_l_ordre(ctx, branchement, environnement, le_mois.min(c), &mut suites)?,
        None => None,
    };
    let ordre_test = match constitution {
        Some(c) => prochain_ordre_de_test(ctx, le_mois, nic, c),
        None => Ok(None),
    }
    .map(|o| o.map(|c| c.max(trace.ordre)));
    // LE DEPOT REEL PART (`envois_en_fond`) ; un essai se suit dans sa boite, qui en attend le compte rendu.
    if mode == Mode::Reel {
        // Un signalement part d'un imprevu, pas de l'etape DSN du mois : son geste reste a sa place.
        let (quoi, place) = if trace.est_signalement() {
            ("Signalement", crate::envois_en_fond::PlaceDeLEnvoi::Ailleurs)
        } else {
            ("DSN", crate::envois_en_fond::PlaceDeLEnvoi::Etape { mois: le_mois, etape: crate::etapes::QuelleEtape::Dsn, part: crate::envois_en_fond::CeQuiPartDeLEtape::Dsn(nic.cloned()) })
        };
        crate::envois_en_fond::partir(ctx, || ce_qui_part(&chemin, crate::depots::Quoi::Dsn, place, format!("{} {}", quoi, socle::texte::de(&le_mois.libelle(socle::mois::Graphie::Accentuee)))))?;
    }
    let ordre_test = match ordre_test {
        Ok(o) => o,
        Err(e) => {
            crate::gestes::suites::faire(ctx, suites)?;
            return Err(e);
        }
    };
    let deja = etats::deja_depose(&envois::journal::lu(&ctx.racine)?.lignes, Acte::Dsn, &Empreinte::des_octets(&octets).courte());
    let d = envois::depot_acte::Depot { chemin, mois: le_mois, evenement, mode, qui: qui.to_string(), preuve: forme, repetition, versions, deja };
    let detail = envois::depot_acte::detail_dsn(&d, &trace, &envoye, ordre_test);
    let lettre = envois::depot_acte::lettre_dsn(ctx, porte, &octets, mode, environnement, ordre_test, mdp);
    let joue = lettre.joue();
    let racine = ctx.racine.clone();
    Pas::poster(lieu, joue, move || lettre.porter(), move |recu| {
        let mut suites = suites;
        let fait = envois::depot_acte::agrafer(&racine, d, detail, recu, &mut suites);
        Box::new(move |l: &L| {
            let ctx = l.ctx();
            let fait = fait.and_then(|mut f| {
                f.ligne = envois::depot_acte::repondu_aussitot(ctx, joue, f.ligne, &mut suites)?;
                Ok(f)
            });
            let faites = crate::gestes::suites::faire(ctx, suites)?;
            let mut fait = fait?;
            // Sans plate-forme lue, le journal et les bilans deja archives ont decide : cela se dit, jamais en silence.
            if let Some(pourquoi) = pas_lue {
                fait.suites.push(format!(
                    "La plate-forme n'a pas pu être consultée ({}) : l'essai est parti {} d'après le journal de ce dossier et les retours déjà archivés, qui ne savent que ce que ce dossier a déposé et relevé. Un essai déposé d'ailleurs sous le même SIRET (l'atelier, un autre poste) a pu prendre cet ordre : la plate-forme le refuserait (B1-208-10). Pour en être sûr : relever les retours, puis redéposer.",
                    pourquoi.trim_end_matches('.'),
                    match ordre_test {
                        Some(n) => format!("en annule-et-remplace à l'ordre {}", n),
                        None => "en normale, à l'ordre du fichier".to_string(),
                    }
                ));
            }
            fait.suites.extend(faites.phrases());
            Ok(Pas::Fait(fait))
        })
    })
}

// ----------------------------------------------------------------------- la DPAE

/// Depose une DPAE. Meme ordre, memes regles que la DSN. La DPAE
/// declare des EMBAUCHES, et le journal retient lesquelles (salarie, premier jour).
/// Le client Urssaf est celui du compte de la compagnie, ses identifiants verifies avant que rien parte.
pub(crate) fn deposer_dpae<L: Lieu>(lieu: &L, fichier: &Path, mode: Mode, preuve: Option<&Preuve>, qui: &str, contournement: &str) -> R<Pas<DepotFait, L>> {
    let ctx = lieu.ctx();
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.racine);
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    let porte = branchement.ouvrir_le_depot(Acte::Dpae)?;
    let chemin = fichier.to_path_buf();
    let apercu = crate::depots::apercu_depot_dpae(ctx, &chemin)?;
    let octets = crate::depots::lire_octets(&chemin)?;
    let le_mois = apercu.mois.ok_or_else(|| erreur(Classe::Refuse, "Ce fichier ne déclare aucune embauche datée : il ne dit pas son mois. Rien n'est parti."))?;

    if mode == Mode::Reel && apercu.mode != Some(Mode::Reel) {
        return Err(erreur(
            Classe::Refuse,
            format!(
                "Le fichier porte l'indicateur {} (envoi de test) : déposé en réel, il ne déclarerait rien. Rien n'est parti : envoyez les DPAE du mois par « Envoyer les DPAE… », qui écrit leur fichier lui-même.",
                apercu.indicateur
            ),
        ));
    }

    let (mut forme, mut repetition) = (String::new(), None);
    if mode == Mode::Reel {
        let demande = crate::coffre::demande(&ctx.racine, &crate::depots::geste_dpae(Some(le_mois)))?;
        if compagnie::preuve::a_taper(ctx, preuve)? {
            let (fichier, qui, contournement) = (chemin.clone(), qui.to_string(), contournement.to_string());
            return Ok(Pas::taper(ctx.racine.clone(), demande, move |l: &L, m| {
                let preuve = Preuve::du_mot_de_passe(Some(m.map_err(|e| e.reclasser(Classe::PreuveInsuffisante))?));
                deposer_dpae(l, &fichier, mode, Some(&preuve), &qui, &contournement)
            }));
        }
        forme = verifier_preuve(ctx, preuve, &demande)?;
        // LA REPETITION, apres la preuve : le fichier sur le disque porte toujours l'indicateur reel, et c'est
        // NOUS qui le basculons en test juste en dessous.
        let lignes = envois::journal::lu(&ctx.racine).map(|j| j.lignes)?;
        repetition = Some(exiger_repetition(&lignes, Acte::Dpae, &chemin, contournement)?);
    }

    let mut contenu = octets.clone();
    if mode == Mode::Test {
        contenu = depot::basculer_dpae(&contenu, depot::LONGUEUR_DPAE)?;
    }

    let joue = branchement.joue();
    let mut client: Option<Client> = None;
    if !joue {
        let mdp = motdepasse_organisme(ctx, "urssaf", preuve.and_then(|p| p.motdepasse.as_ref()))?;
        let c = Client::dpae(ctx, false, mdp);
        let soucis = c.verifier_identifiants()?;
        client = Some(c);
        if !soucis.is_empty() {
            return Err(erreur(Classe::Refuse, format!("Ces points feraient echouer la connexion MtoM. Rien n'est envoye :\n  {}", soucis.join("\n  "))));
        }
        if depot::mode_dpae(&contenu) == Some(Mode::Reel) {
            refuser_si_copie(ctx, "une DPAE reelle")?;
        }
    }

    let embauches: Vec<EmbaucheDeclaree> = apercu
        .embauches
        .iter()
        .map(|l| {
            Ok(EmbaucheDeclaree {
                salarie: l.salarie.clone().ok_or_else(|| socle::refus!("{} : aucune fiche ne porte l'identité de cette embauche du fichier.", l.nom))?,
                numero: l.numero.clone(),
                contrat: l.contrat,
            })
        })
        .collect::<R<_>>()?;
    // La version de chaque engagement dont l'embauche part : une date d'embauche qui change ensuite le dit.
    let declare = |cle: &IdSalarie, n: &NumeroContrat| embauches.iter().any(|x| x.salarie == *cle && x.numero.as_ref() == Some(n));
    let versions = envois::journal::versions_du_mois(ctx, compagnie, le_mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?, |cle, n, _| declare(cle, n))?;
    if mode == Mode::Reel {
        let part = crate::envois_en_fond::CeQuiPartDeLEtape::Contrats(embauches.iter().map(|x| (x.salarie.clone(), x.numero.clone())).collect());
        let place = crate::envois_en_fond::PlaceDeLEnvoi::Etape { mois: le_mois, etape: crate::etapes::QuelleEtape::Dpae, part };
        crate::envois_en_fond::partir(ctx, || ce_qui_part(&chemin, crate::depots::Quoi::Dpae, place, format!("DPAE {}", socle::texte::de(&le_mois.libelle(socle::mois::Graphie::Accentuee)))))?;
    }
    // UN ACTE, UNE PREUVE : la demande de taux part sous celle de la DPAE.
    let meme = match mode {
        Mode::Reel => Some(Preuve { donnee: Some(forme.clone()), motdepasse: preuve.and_then(|p| p.motdepasse.clone()) }),
        Mode::Test => None,
    }
    .or_else(|| preuve.cloned());
    let d = envois::depot_acte::Depot { chemin, mois: le_mois, evenement: None, mode, qui: qui.to_string(), preuve: forme, repetition, versions, deja: apercu.deja_depose.clone() };
    let detail = envois::depot_acte::detail_dpae(&d, embauches.clone());
    let lettre = envois::depot_acte::lettre_dpae(porte, mode, contenu, client);
    let racine = ctx.racine.clone();
    let (qui, contournement) = (qui.to_string(), contournement.to_string());
    Pas::poster(lieu, joue, move || lettre.porter(), move |recu| {
        let mut suites = Suites::default();
        let fait = envois::depot_acte::agrafer(&racine, d, detail, recu, &mut suites);
        Box::new(move |l: &L| {
            let ctx = l.ctx();
            let fait = fait.and_then(|mut f| {
                f.ligne = envois::depot_acte::repondu_aussitot(ctx, joue, f.ligne, &mut suites)?;
                Ok(f)
            });
            let faites = crate::gestes::suites::faire(ctx, suites)?;
            let mut fait = fait?;
            fait.suites.extend(faites.phrases());
            let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.racine);
            let paies = paies_des_embauches(ctx, compagnie, le_mois, &embauches);
            Ok(deposer_les_amorcages(l, le_mois, paies, mode, meme, qui, contournement, AVEC_LA_DPAE)?.map(move |dit| {
                fait.suites.extend(dit);
                fait
            }))
        })
    })
}

/// LA DEMANDE DE TAUX DE PAS PART AVEC LA DPAE : pour chaque paie de `paies` (les embauches de la DPAE de `mois`) dont le
/// salarie n'a pas de taux valide au jour de son versement, et dont aucune demande n'attend sa reponse
/// (`amorcage_demande::a_combler`), le signalement d'amorcage (nature 08, motif 01) s'ecrit dans les sorties de `mois`,
/// dans le geste, a la suite des signalements deja partis, et part
/// dans le meme mode, sous la meme preuve, par le chemin de tout signalement (`deposer_dsn`). En reel, il part sur le
/// bilan de son test : le test de ces octets se fait d'abord s'il n'est pas fait (un depot de test ne conserve rien,
/// regle 10), et s'il n'est pas encore releve, les retours de la journee se relevent une fois. La DGFiP repond sous cinq
/// jours ouvres (compte rendu de nature 94). Il ne fait jamais echouer la DPAE, deja partie : une demande qui ne part pas
/// reste a faire, et se dit ; en reel, elle se note aussi au journal des incidents (`noter_la_demande_restee`). Rend ce
/// qu'est devenue chaque demande, en une phrase.
///
/// UN SEUL CHEMIN, DEUX PORTES : le depot de la DPAE (`paies_des_embauches`, `avec` : `AVEC_LA_DPAE`), et la route
/// `demander-taux`, qui le reprend pour un salarie avec ses paies a venir (`paies_a_venir_du_salarie`, `mois` : celui du
/// present ; `avec` : rien). Des paies qui ne se lisent pas, ou un tri (`a_combler`) qui refuse, se disent et, en reel,
/// se notent sans salarie : aucune demande n'etait encore retenue.
///
/// Chaque demande poste son depot (`deposer_dsn`) ; la suivante part apres le recu de la precedente.
#[allow(clippy::too_many_arguments)]
pub(crate) fn deposer_les_amorcages<L: Lieu>(lieu: &L, mois: Mois, paies: R<Vec<engagement::calcul::Paie>>, mode: Mode, preuve: Option<Preuve>, qui: String, contournement: String, avec: &'static str) -> R<Pas<Vec<String>, L>> {
    use compagnie::amorcage_demande as ad;
    let ctx = lieu.ctx();
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.racine);
    let en = match mode {
        Mode::Reel => "",
        Mode::Test => " en test",
    };
    let (paies, lignes) = match paies.and_then(|paies| ad::a_combler(ctx, &paies, declarations::amorcage::EMBAUCHE, false).map(|l| (paies, l))) {
        Ok(x) => x,
        Err(e) => {
            noter_la_demande_restee(ctx, mode, None, mois, &e.phrase);
            return Ok(Pas::Fait(vec![format!("La demande de taux de prélèvement à la source n'est pas partie{} : {}", en, e.phrase)]));
        }
    };
    let (retenues, ecartees): (Vec<ad::Ligne>, Vec<ad::Ligne>) = lignes.into_iter().partition(|l| l.pourquoi_pas.is_empty());
    // UNE PHRASE PAR RAISON, pas par salarie : la phrase du depot tient dans sa place quel que soit le nombre d'embauches.
    let noms = |v: &[String]| v.join(", ");
    let mut par_raison: Vec<(String, Vec<String>)> = Vec::new();
    for l in &ecartees {
        match par_raison.iter_mut().find(|(r, _)| *r == l.pourquoi_pas) {
            Some((_, v)) => v.push(ctx.nomme(&l.salarie)),
            None => par_raison.push((l.pourquoi_pas.clone(), vec![ctx.nomme(&l.salarie)])),
        }
    }
    let mut dit: Vec<String> = par_raison.iter().map(|(r, v)| format!("Taux de PAS non demandé pour {} : {}.", noms(v), r)).collect();
    if retenues.is_empty() {
        return Ok(Pas::Fait(dit));
    }
    // Le fichier s'ecrit reel ; son depot de test le bascule en memoire (`envois::depot::basculer_dsn`).
    // Dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une annee close).
    let ecrits = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois).and_then(|s| {
        s.ecrire(|sorties| ad::ecrire(ctx, compagnie, &paies, &retenues, declarations::amorcage::EMBAUCHE, &documents::PieceDuMois::Amorcage.dossier().sous(sorties), ctx.aujourdhui, Mode::Reel))
    })
    .and_then(|f| ad::noter(ctx, &f).map(|_| f.into_iter().map(|(chemin, _)| chemin).collect::<Vec<std::path::PathBuf>>()));
    let fichiers = match ecrits {
        Ok(f) => f,
        Err(e) => {
            for l in &retenues {
                noter_la_demande_restee(ctx, mode, Some(&l.salarie), mois, &e.phrase);
            }
            dit.push(format!("La demande de taux de prélèvement à la source n'est pas partie{} : {}", en, e.phrase));
            return Ok(Pas::Fait(dit));
        }
    };
    let s = Demandes { mois, mode, preuve, qui, contournement, avec, en, dit, restantes: retenues.into_iter().zip(fichiers).collect::<Vec<_>>().into_iter(), releve: false, parties: Vec::new(), en_attente: Vec::new() };
    demander(lieu, s)
}

/// LES DEMANDES DE TAUX QUI PARTENT L'UNE APRES L'AUTRE (`deposer_les_amorcages`) : celles qui restent, et ce qu'on en
/// sait deja.
struct Demandes {
    mois: Mois,
    mode: Mode,
    preuve: Option<Preuve>,
    qui: String,
    contournement: String,
    avec: &'static str,
    en: &'static str,
    dit: Vec<String>,
    restantes: std::vec::IntoIter<(compagnie::amorcage_demande::Ligne, std::path::PathBuf)>,
    /// Les retours de la journee se relevent une fois.
    releve: bool,
    parties: Vec<String>,
    /// Les demandes dont le reel attend son test, par ce qu'en dit le test : une phrase par raison.
    en_attente: Vec<(&'static str, Vec<String>)>,
}

/// Le fichier `f` a-t-il deja sa repetition conforme ? Un fichier ou un journal qui ne se lit pas se dit.
fn repetition_du_fichier(ctx: &Contexte, f: &Path) -> R<etats::Repetition> {
    let octets = socle::fichiers::octets(f).map_err(|e| socle::echec::du_disque(f, &e))?;
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;
    let nom = NomDeFichier::du(f)?;
    Ok(etats::repetition(&lignes, Acte::Dsn, &Empreinte::des_octets(&octets).courte(), &nom))
}

/// LA DEMANDE SUIVANTE : en reel, son test d'abord s'il n'est pas fait (un depot de test ne conserve rien, regle 10).
fn demander<L: Lieu>(lieu: &L, mut s: Demandes) -> R<Pas<Vec<String>, L>> {
    let Some((l, fichier)) = s.restantes.next() else { return Ok(Pas::Fait(s.fin())) };
    if s.mode == Mode::Test {
        return deposer_la_demande(lieu, s, l, fichier);
    }
    match repetition_du_fichier(lieu.ctx(), &fichier).map(|r| r.conforme.is_some()) {
        Ok(true) => deposer_la_demande(lieu, s, l, fichier),
        Ok(false) => {
            let teste = deposer_dsn(lieu, &fichier, Mode::Test, s.preuve.as_ref(), &s.qui, false, &s.contournement);
            guichet::ensuite(lieu, teste, move |lieu, r| match r {
                Ok(_) => deposer_la_demande(lieu, s, l, fichier),
                Err(e) => conclure(lieu, s, l, &fichier, Err(e)),
            })
        }
        Err(e) => conclure(lieu, s, l, &fichier, Err(e)),
    }
}

/// LA DEMANDE PART dans son mode. Un reel qui attend encore son bilan fait relever les retours de la journee, une fois :
/// le releve qui se refuse est la raison de cette demande restee a faire ; ce qu'il a a dire se dit avec la demande, sauf
/// la conduite apres un signalement refuse : le refus de son test se dit en une phrase (`conclure`), et la conduite se lit
/// sous le bilan, dans l'Historique (`historique_mois`).
fn deposer_la_demande<L: Lieu>(lieu: &L, s: Demandes, l: compagnie::amorcage_demande::Ligne, fichier: std::path::PathBuf) -> R<Pas<Vec<String>, L>> {
    let part = deposer_dsn(lieu, &fichier, s.mode, s.preuve.as_ref(), &s.qui, false, &s.contournement);
    guichet::ensuite(lieu, part, move |lieu, r| {
        let mut s = s;
        if s.mode == Mode::Reel && !s.releve && matches!(&r, Err(e) if e.classe == Some(Classe::RepetitionManquante)) {
            s.releve = true;
            let releve = envois::releve_retours::PlageDuReleve::derniere_journee()
                .and_then(|plage| crate::gestes::releve::relever_retours(lieu.ctx(), plage, false, EnvironnementNetEntreprises::Production, None, envois::releve_retours::CanalDesRetours::Dsn));
            return match releve {
                Ok((_, a_dire)) => {
                    s.dit.extend(a_dire.incidents);
                    s.dit.extend(a_dire.a_faire);
                    let part = deposer_dsn(lieu, &fichier, s.mode, s.preuve.as_ref(), &s.qui, false, &s.contournement);
                    guichet::ensuite(lieu, part, move |lieu, r| conclure(lieu, s, l, &fichier, r.map(|_| ())))
                }
                Err(e) => conclure(lieu, s, l, &fichier, Err(e)),
            };
        }
        conclure(lieu, s, l, &fichier, r.map(|_| ()))
    })
}

/// CE QU'EST DEVENUE LA DEMANDE de `l`, puis la suivante.
fn conclure<L: Lieu>(lieu: &L, mut s: Demandes, l: compagnie::amorcage_demande::Ligne, fichier: &Path, fait: R<()>) -> R<Pas<Vec<String>, L>> {
    let ctx = lieu.ctx();
    let (mode, mois) = (s.mode, s.mois);
    let qui_demande = ctx.nomme(&l.salarie);
    match fait {
        Ok(_) => s.parties.push(qui_demande),
        // LE REEL QUI ATTEND SON TEST : la demande dit en mots ou en est son test ; ce que le bilan a refuse se lit
        // au journal des depots et dans l'Historique.
        Err(e) if e.classe == Some(Classe::RepetitionManquante) => match repetition_du_fichier(ctx, fichier) {
            Ok(r) => {
                let raison = match (&r.conforme, r.ratees.is_empty()) {
                    (None, false) => "son test a été refusé",
                    (Some(_), _) => "son test n'a pas encore de réponse",
                    (None, true) => "son test n'a pas été fait",
                };
                noter_la_demande_restee(ctx, mode, Some(&l.salarie), mois, raison);
                match s.en_attente.iter_mut().find(|(x, _)| *x == raison) {
                    Some((_, v)) => v.push(qui_demande),
                    None => s.en_attente.push((raison, vec![qui_demande])),
                }
            }
            // Le test qui ne se relit pas se dit, avec ce qui a retenu la demande.
            Err(m) => {
                noter_la_demande_restee(ctx, mode, Some(&l.salarie), mois, &m.phrase);
                s.dit.push(format!("La demande de taux de prélèvement à la source de {} n'a pas pu partir : {} Elle reste à faire.", qui_demande, m.phrase));
            }
        },
        Err(e) => {
            noter_la_demande_restee(ctx, mode, Some(&l.salarie), mois, &e.phrase);
            s.dit.push(format!("La demande de taux de prélèvement à la source de {} n'est pas partie{} : {} Elle reste à demander.", qui_demande, s.en, e.phrase));
        }
    }
    demander(lieu, s)
}

impl Demandes {
    /// Ce qu'est devenue chaque demande, en une phrase.
    fn fin(self) -> Vec<String> {
        let Demandes { mode, en, avec, mut dit, parties, en_attente, .. } = self;
        let noms = |v: &[String]| v.join(", ");
        for (raison, qui) in &en_attente {
            dit.push(format!("La demande de taux de prélèvement à la source de {} n'a pas pu partir : {}. Elle reste à faire.", noms(qui), raison));
        }
        // UN ACCUSE OK N'EST PAS UNE DEMANDE ACCEPTEE (regle 5) : a ce moment, la demande est deposee ; en reel, le taux se
        // lit dans le compte rendu de la DGFiP (nature 94), au releve des retours. Un depot de test n'en rend aucun.
        if !parties.is_empty() {
            let retour = match mode {
                Mode::Reel => " : le taux se lit dans le retour de la DGFiP",
                Mode::Test => "",
            };
            dit.insert(0, format!("Demande de taux de PAS déposée{}{} pour {}{}.", en, avec, noms(&parties), retour));
        }
        dit
    }
}


/// Ce que dit la demande de taux partie avec la DPAE.
const AVEC_LA_DPAE: &str = " avec la DPAE";

/// UNE DEMANDE DE TAUX QUI NE PART PAS, EN REEL, est un defaut du logiciel (Leandre : une demande qui ne peut pas partir
/// doit lui arriver en incident) et se note au journal des incidents : le salarie par sa cle, jamais son nom ni son NIR
/// (aucun quand rien n'etait encore retenu), le mois, la raison. En test, rien ne se note. Une note qui ne s'ecrit pas ne
/// fait rien echouer (la DPAE est partie, et la demande se dit dans la reponse) : elle se dit au journal du moteur.
fn noter_la_demande_restee(ctx: &Contexte, mode: Mode, salarie: Option<&IdSalarie>, mois: Mois, raison: &str) {
    if mode != Mode::Reel {
        return;
    }
    let resume = format!("La demande de taux de prélèvement à la source n'est pas partie : {}", raison);
    let note = compagnie::incidents::Note {
        nature: compagnie::incidents::LOGICIEL,
        resume: &resume,
        ou: "demande-de-taux",
        quoi: "demande de taux restée à faire",
        detail: DemandeDeTauxRestee { salarie, mois, raison },
        trace: None,
        sans_contexte: false,
    };
    if let Err(e) = compagnie::incidents::noter(&ctx.racine, &note) {
        eprintln!("La demande de taux restée à faire ne se note pas au journal des incidents : {}", e.en_lignes());
    }
}

/// Ce que l'incident d'une demande de taux restee a faire porte a l'editeur.
#[derive(serde::Serialize)]
struct DemandeDeTauxRestee<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    salarie: Option<&'a IdSalarie>,
    mois: Mois,
    raison: &'a str,
}

/// Les engagements valides de `mois` que nomment les embauches d'une DPAE (`salarie`, `numero`), vus comme des embauches.
/// Ce qui ne se lit pas remonte tel qu'il est : un manque de la compagnie se dit manque, une panne du disque, panne.
fn paies_des_embauches(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, embauches: &[EmbaucheDeclaree]) -> R<Vec<engagement::calcul::Paie>> {
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    // Un mois sans engagement valide n'a aucune embauche declaree.
    let saisie = engagement::etats::validees_du_mois(ctx, compagnie, mois, &departs)?;
    let declaree = |p: &engagement::calcul::Paie| {
        embauches.iter().any(|e| e.salarie == p.salarie.id && e.numero.as_ref() == p.engagement.numero.as_ref())
    };
    let mut paies = Vec::new();
    let engagements = saisie.map(|(data, _)| engagement::engagements_de_la_saisie(ctx, compagnie, &data)).transpose()?;
    for e in engagements.into_iter().flatten() {
        let p = engagement::embauche(ctx, &e)?;
        if declaree(&p) {
            paies.push(p);
        }
    }
    Ok(paies)
}

/// LES PAIES A VENIR DE `salarie`, vues comme des embauches (`engagement::embauche`, comme `paies_des_embauches`) : ses
/// engagements valides du mois du present et des mois d'apres que la saisie a touches, quelle que soit la DPAE qui les a
/// declares (faite ici, ailleurs, ou importee). Les engagements des autres salaries ne se lisent pas.
pub(crate) fn paies_a_venir_du_salarie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie) -> R<Vec<engagement::calcul::Paie>> {
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let present = engagement::etats::mois_present(ctx);
    let sien = |v: &engagement::etats::Valide| v.objet().brut.saisie.carte.salarie.as_ref() == Some(salarie);
    let mut paies = Vec::new();
    for mois in engagement::stock::mois_saisis(&ctx.racine)?.into_iter().filter(|m| *m >= present) {
        let saisie = engagement::etats::validees_du_mois_parmi(ctx, compagnie, mois, &departs, &sien)?;
        let engagements = saisie.map(|(data, _)| engagement::engagements_de_la_saisie(ctx, compagnie, &data)).transpose()?;
        for e in engagements.into_iter().flatten().filter(|e| e.salarie == *salarie) {
            paies.push(engagement::embauche(ctx, &e)?);
        }
    }
    Ok(paies)
}
