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
use std::path::{Path, PathBuf};

use droit::contexte::Contexte;
use declarations::dsn_ecrite::TraceDeLaDsn;
use droit::natures::NumeroDOrdre;
use envois::depot;
use envois::etats;
use socle::echec::R;
use socle::echec::erreur;
use envois::releve_retours::{ALaBoite, Client, EnvironnementNetEntreprises};
use envois::suites::Suites;
use crate::guichet::ApresLaBoite;
use documents::Acte;
use envois::journal::{EmbaucheDeclaree, Ligne, Ouverture, Version};
use droit::contexte::IdSalarie;
use engagement::numeros::NumeroContrat;
use socle::fichiers::{Empreinte, NomDeFichier};
use socle::mode::Mode;
use socle::mois::Mois;

pub use envois::depot_acte::DepotFait;
use socle::echec::Echec;
use socle::forme::PhraseMasquee;
use socle::masque::DetailMasque;
use compagnie::preuve::{motdepasse_organisme, verifier_preuve, Preuve};
use crate::guichet::{AuGuichet, DeclarationAuGuichet, Escalier};

/// UN REFUS DE DEPOT QUI PORTE OU EN EST LE TEST DU FICHIER : sa phrase, et l'etat a part (`routes::enveloppe::APart`,
/// case `etat`).
#[track_caller]
fn avec_etat(classe: Classe, message: impl Into<socle::forme::PhraseQuiCite>, etat: &etats::Repetition) -> Echec {
    crate::enveloppe::APart { etat: Some(crate::enveloppe::EtatAPart::Test(Box::new(etat.clone()))), ..Default::default() }.refus(erreur(classe, message))
}

/// LE REFUS D'UNE DSN REELLE DEJA PARTIE POUR LE MOIS (`DsnDejaDeposee`) : l'etat du mois, et ce qui le confirme (son
/// titre ; ne pas renvoyer, le choix par defaut ; renvoyer quand meme, qui repart avec `forcer`).
#[track_caller]
fn dsn_deja_partie(message: impl Into<socle::forme::PhraseQuiCite>, etat: &compagnie::etat_dsn::EtatDsn) -> Echec {
    let confirmer = crate::ecran::ConfirmerLeGeste {
        titre: "DSN déjà partie".into(),
        encarts: Vec::new(),
        jour: None,
        non: "Ne pas renvoyer".into(),
        oui: "Renvoyer quand même".into(),
        cle: crate::declaration::cle!(crate::depots::ChargeDeposer, forcer).into(),
    };
    let a_part = crate::enveloppe::APart { etat: Some(crate::enveloppe::EtatAPart::Dsn(etat.clone())), confirmer: Some(confirmer), ..Default::default() };
    a_part.refus(erreur(Classe::DsnDejaDeposee, message))
}

// -------------------------------------------------------- la repetition avant l'irreversible

/// Le refus, ecrit pour qu'on sache quoi faire dans la minute, a l'ecran comme par `moteur route` : un test qui a RATE se
/// corrige, un test PERIME se refait, une absence de test se fait, par la route `deposer` sans `reel`.
fn phrase_repetition(quoi: &str, etat: &etats::Repetition) -> socle::forme::PhraseQuiCite {
    let acte: &'static str = if quoi == "dsn" { "la DSN" } else { "la DPAE" };
    let quand = |l: &envois::journal::Ligne| l.quand().dit();
    let situation = if let Some(c) = &etat.conforme {
        socle::cite!(
            "Ce contenu est parti en test le {}, et son compte rendu n'est pas encore arrivé : l'accusé d'enregistrement dit que l'envoi est reçu, pas qu'il est conforme. Relevez les retours, puis envoyez le réel.",
            quand(c)
        )
    } else if let Some(l) = etat.ratees.last() {
        socle::cite!(
            "Ce contenu a été essayé en test le {}, et l'essai a échoué : {}. C'est cela qu'il faut corriger, puis le déposer de nouveau en test.",
            quand(l),
            etats::pourquoi_rate(l)
        )
    } else if let Some(l) = etat.perimees.last() {
        socle::cite!("Un fichier du même nom a été essayé en test le {}, mais son contenu a changé depuis : déposez d'abord ce fichier en test.", quand(l))
    } else {
        "Ce contenu n'a jamais été déposé en test : déposez d'abord ce fichier en test.".into()
    };
    socle::forme::PhraseQuiCite::mots("Dépôt réel de ")
        .puis_mots(acte)
        .puis_mots(" refusé : rien n'est parti. ")
        .puis(situation)
        .puis_mots(" Si le service de test est indisponible et que l'échéance ne peut pas attendre, le réel part avec un motif écrit (contournement), noté au journal des dépôts.")
}

/// OU EN EST LE TEST DU FICHIER `chemin`, tel qu'il est sur le disque (`etats::repetition`).
pub(crate) fn repetition_du_fichier(lignes: &[Ligne], quoi: Acte, chemin: &Path) -> R<etats::Repetition> {
    let octets = socle::fichiers::octets(chemin).map_err(|e| socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque))?;
    Ok(etats::repetition(lignes, quoi, &Empreinte::des_octets(&octets).courte(), &NomDeFichier::du(chemin)?))
}

/// Leve tant que ce contenu n'a pas ete repete ; rend ce qu'il faut noter. LA SORTIE
/// DE SECOURS EST VOULUE, et elle est tracee : un motif ECRIT (dix caracteres au moins) passe outre ; ce
/// qu'on refuse, c'est le contournement SILENCIEUX.
fn exiger_repetition(lignes: &[Ligne], quoi: Acte, chemin: &Path, contournement: &str) -> R<Ouverture> {
    let etat = repetition_du_fichier(lignes, quoi, chemin)?;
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
                socle::cite!("Défaut du logiciel : le signalement cite le contrat {} sans le matricule de son salarié (S21.G00.30.019) : le signaler au développeur.", numero),
            )
        })?;
        cites.push((m, numero));
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let ecrits = MatriculesEcrits::du_signalement(ctx, compagnie, trace, &cites, &departs)?;
    let cite = |cle: &IdSalarie, numero: &NumeroContrat| ecrits.de(cle, numero).is_some_and(|m| cites.iter().any(|(c, n)| *n == numero && *c == m));
    let versions = envois::journal::versions_du_mois(ctx, mois, &departs, |cle, numero, _| cite(cle, numero))?;
    if let Some((m, n)) = cites.iter().find(|(m, n)| !versions.iter().any(|v| v.numero == **n && ecrits.de(&v.salarie, &v.numero) == Some(*m))) {
        return Err(erreur(
            Classe::Refuse,
            socle::cite!(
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
                socle::cite!("Défaut du logiciel : une déclaration de nature {} se dépose comme un signalement : le signaler au développeur.", trace.nature.code()),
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
            socle::cite!("Copie de developpement : {} ne part jamais d'ici. Les essais se font en test ; pour le faire en vrai, ouvrir la vraie compagnie.", quoi),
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
            socle::cite!(
                "{} ne dit pas, dans son en-tête, sa nature, son envoi, son type, son numéro d'ordre, ce qu'il déclare, sa date de constitution et son établissement : il ne part pas. Refaire la DSN. Rien n'est parti.",
                NomDeFichier::du(chemin)?
            ),
        )),
    }
}

/// `prochain_ordre_de_test` : l'ordre a donner au prochain essai de ce mois, ou `None` pour le premier (il part en
/// normale, a l'ordre du fichier). Les suivants partent en annule-et-remplace, au-dessus de ce que la base d'essai
/// connait, d'apres deux sources : ce que la plate-forme a dit, ses bilans rapportes et ranges au depot (`Preparation::ALaBoite`)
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
            socle::cite!(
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
/// rouvert s'il n'est pas alle au bout ; le fichier s'y designe par son chemin dans les sorties de son mois, relatif a la
/// compagnie `racine` (`depots::DeclarationEcrite`) : une charge ne nomme jamais un chemin absolu.
fn ce_qui_part(racine: &Path, chemin: &Path, sorte: crate::depots::Quoi, place: crate::envois_en_fond::PlaceDeLEnvoi, quoi: String) -> R<crate::envois_en_fond::EnvoiQuiPart> {
    let d = crate::depots::Designation { quoi: sorte, ..crate::depots::Designation::du_fichier(crate::depots::DeclarationEcrite::du_fichier(racine, chemin)?.chemin()) };
    Ok(crate::envois_en_fond::EnvoiQuiPart { quoi, place, refaire: Some(crate::etapes::refaire_le_depot(d)), avertissements: Vec::new() })
}

/// CE QUE LA PREPARATION D'UN DEPOT REND (`poster_dsn`, `poster_dpae`), dans la marche qui poste (`deposer`) : la lettre,
/// sa copie ecrite (au guichet si elle va au monde) ; ou, pour un reel que rien ne prouve encore, la demande du mot de passe a taper avant
/// d'ecrire quoi que ce soit ; ou la declaration dont une lettre attend encore son recu au guichet ; ou l'essai d'une
/// mensuelle au monde, dont l'ordre attend les bilans de la plate-forme : l'aller, puis la marche qui les range et ecrit
/// la lettre.
pub(crate) enum Preparation {
    Lettre(Postee),
    ATaper { racine: PathBuf, demande: compagnie::demande::DemandeDuMotDePasse },
    Occupe(DeclarationAuGuichet),
    ALaBoite(Box<ApresLaBoite<Option<AuGuichet>, R<ALaBoite>, PosterApresLesBilans>>),
}

/// La marche qui poste un essai de mensuelle apres ses bilans : elle rend sa place au guichet et reprend tout, sur eux.
type PosterApresLesBilans = Box<dyn FnOnce(&Contexte, Option<AuGuichet>, Option<crate::gestes::releve::RelevePosee>) -> R<Preparation>>;

/// UNE LETTRE POSTEE : ce que le transport porte (`lettre`), et la copie a laquelle son recu s'agrafe (`depot`,
/// `detail`, dans le dossier `racine`) ; les suites deja la, et ce que le depot dira de plus (`dit`). Une lettre du monde
/// est au guichet (`au_guichet`) jusqu'a ce que son recu soit agrafe ; une lettre jouee n'y va pas (`guichet::au_guichet`).
pub(crate) struct Postee {
    lettre: envois::depot_acte::LettreDeDepot,
    racine: PathBuf,
    depot: envois::depot_acte::Depot,
    detail: envois::depot_acte::DetailDuDepot,
    suites: Suites,
    dit: Vec<String>,
    au_guichet: Option<AuGuichet>,
}

/// LE RECU AGRAFE A LA COPIE (`Postee::porter_et_agrafer`) : ce qu'il a fait du depot, accepte ou refuse, et ses suites,
/// qui se font dans la marche d'apres (`suivre`), dans le dossier `racine` ; ce que la preparation disait de plus (`dit`).
struct Agrafee {
    racine: PathBuf,
    fait: R<DepotFait>,
    suites: Suites,
    dit: Vec<String>,
    joue: bool,
}

impl Postee {
    /// LE TRANSPORT PORTE LA LETTRE (il ne lit rien de la compagnie) : celle du monde hors de toute marche, celle que le
    /// simulateur joue dans la marche du depot ; puis, dans sa marche, le recu s'agrafe a la copie, par la seule racine,
    /// quoi qu'il arrive (`envois::depot_acte::agrafer`). La copie quitte alors le guichet.
    fn porter_et_agrafer(self) -> Agrafee {
        let Postee { lettre, racine, depot, detail, mut suites, dit, au_guichet } = self;
        let joue = lettre.joue();
        let recu = lettre.porter();
        let fait = crate::marche(|| envois::depot_acte::agrafer(&racine, depot, detail, recu, &mut suites));
        drop(au_guichet);
        Agrafee { racine, fait, suites, dit, joue }
    }
}

impl Agrafee {
    /// LA SUITE DU DEPOT, dans une marche de l'escalier (pour une lettre du monde, celle d'apres l'agrafe ; pour une lettre
    /// jouee, celle du depot), sur sa compagnie : les retours d'un organisme joue
    /// rattaches, ses suites faites (le refus aussi), ce qu'elles disent ajoute a ce que dit le depot ; puis `puis`, dans
    /// la meme marche, sur la compagnie (`Ok`). CE QUI EST PARTI NE SE PERD PAS : une compagnie qui ne se rouvre pas
    /// fait les suites qui ne demandent que son dossier (`suites::faire_sans_compagnie`), et `puis` se fait sans elle
    /// (`Err` : ce qui l'en a empechee) ; des suites qui ne se font pas se disent avec le depot, et pourquoi la compagnie
    /// ne s'est pas rouverte. CE QUI EST PARTI SE DIT : des retours joues qui ne se rattachent pas (`repondu_aussitot`) ne
    /// changent pas un depot parti en refus, ils se disent a sa suite. Le refus d'un depot reste son refus, et ce que la
    /// preparation disait, ce que ses suites n'ont pas pu faire et ce qu'elles laissent a faire se disent a sa suite.
    fn suivre<T>(self, escalier: &Escalier, puis: impl FnOnce(Result<&Contexte, &Echec>, R<DepotFait>) -> R<T>) -> R<T> {
        let Agrafee { racine, fait, mut suites, dit, joue } = self;
        let pas_fait = |m: &Echec| format!("Ce qui suit le dépôt n'a pas pu se faire : {}", m.phrase.dite_ici());
        escalier.marche_apres(|ctx| {
            let (fait, faites) = match &ctx {
                Ok(ctx) => {
                    let fait = fait.map(|mut f| {
                        f.suites.extend(dit.iter().cloned());
                        match envois::depot_acte::repondu_aussitot(ctx, joue, f.ligne.clone(), &mut suites) {
                            Ok(ligne) => f.ligne = ligne,
                            Err(m) => f.suites.push(pas_fait(&m)),
                        }
                        f
                    });
                    (fait, crate::gestes::suites::faire(ctx, suites))
                }
                Err(pourquoi) => {
                    let fait = fait.map(|mut f| {
                        f.suites.extend(dit.iter().cloned());
                        f
                    });
                    // Des suites qui ne se font pas sans la compagnie disent aussi pourquoi elle ne s'est pas rouverte.
                    let faites = crate::gestes::suites::faire_sans_compagnie(&racine, suites, pourquoi).map_err(|m| m.reformuler(|p| socle::cite!("{} (la compagnie ne s'est pas rouverte : {})", p, pourquoi.phrase)));
                    (fait, faites)
                }
            };
            let fait = match (fait, faites) {
                (Ok(mut f), Ok(faites)) => {
                    f.suites.extend(faites.phrases());
                    Ok(f)
                }
                (Ok(mut f), Err(m)) => {
                    f.suites.push(pas_fait(&m));
                    Ok(f)
                }
                // Ce que la preparation disait, ce que les suites n'ont pas pu faire (un incident qui ne s'est pas note,
                // la compagnie qui ne s'est pas rouverte) et ce qu'elles laissent a faire se disent avec le refus.
                (Err(e), Ok(faites)) => {
                    let joint: Vec<String> = dit.into_iter().chain(faites.incidents).chain(faites.a_faire).collect();
                    if joint.is_empty() {
                        Err(e)
                    } else {
                        Err(e.reformuler(|p| socle::cite!("{}\n{}", p, joint.join("\n"))))
                    }
                }
                (Err(e), Err(m)) => {
                    let joint: Vec<String> = dit.into_iter().chain(std::iter::once(pas_fait(&m))).collect();
                    Err(e.reformuler(|p| socle::cite!("{}\n{}", p, joint.join("\n"))))
                }
            };
            puis(ctx.as_ref().copied(), fait)
        })
    }
}

/// DEPOSER, sur l'escalier : marche, designer le fichier (`designer`), preparer, ecrire la copie (`ecrire_la_lettre`).
/// UNE LETTRE JOUEE (le simulateur) ne va pas au guichet (`guichet::au_guichet`) : l'organisme joue repond aussitot, et
/// le depot se finit entier dans cette marche (`finir`, sur la compagnie qu'elle tient : `Escalier::Tenue`). UNE LETTRE
/// DU MONDE est au guichet : `finir` la porte hors de toute marche, puis son recu s'agrafe et sa suite se fait, chacun
/// dans sa marche, par l'escalier. Un reel que rien ne prouve encore s'arrete avant d'ecrire : le mot de passe se tape
/// hors de toute marche (`guichet::taper`), puis la marche se refait avec lui, sur le fichier deja designe. Une lettre de
/// la meme declaration deja au guichet (`Preparation::Occupe`) : son recu s'attend hors de toute marche
/// (`guichet::attendre`), puis la marche se refait et rejuge tout, la designation comprise (`designer`). Des bilans a
/// aller chercher (`Preparation::ALaBoite`) : l'aller, puis la marche qui les range prepare de nouveau, et ce qu'elle
/// rend se suit de meme (`guichet::ApresLaBoite::finir`). Rend ce que
/// `finir` rend (il recoit l'escalier, le fichier, la lettre, et le mot de passe tape s'il l'a fallu).
fn deposer<T>(
    escalier: &Escalier,
    designer: impl Fn(&Contexte) -> R<PathBuf>,
    preuve: Option<&Preuve>,
    ecrire_la_lettre: impl Fn(&Contexte, &Path, Option<&Preuve>) -> R<Preparation>,
    finir: impl FnOnce(&Escalier, PathBuf, Postee, Option<Preuve>) -> R<T>,
) -> R<T> {
    /// Ce qu'un tour du depot laisse : le depot joue fini, ou ce que sa preparation a rendu.
    enum TourDuDepot<T> {
        Fini(R<T>),
        Prepare(PathBuf, Preparation),
    }
    let mut finir = Some(finir);
    let mut tapee: Option<Preuve> = None;
    // Le fichier designe avant la frappe du mot de passe : rien n'est parti entre-temps, il ne se refabrique pas.
    let mut designe: Option<PathBuf> = None;
    let sans_suite = || erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : la suite du dépôt est déjà faite.");
    // Ce que la marche d'apres les bilans a prepare, qui se suit comme ce que prepare un tour.
    let mut apres_les_bilans: Option<(PathBuf, Preparation)> = None;
    loop {
        let (fichier, preparation) = match apres_les_bilans.take() {
            Some(prepare) => prepare,
            None => match escalier.marche(|ctx| {
                // CE QUE LA DESIGNATION ECRIT (les paies et les numeros des bulletins qui manquaient a la DSN du mois)
                // se tient dans le brouillon de la marche, pose une fois la lettre ecrite : un refus de la designation
                // ou de la lettre n'ecrit aucune paie.
                let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
                let fichier = match designe.take() {
                    Some(f) => f,
                    None => designer(ctx)?,
                };
                let lettre = ecrire_la_lettre(ctx, &fichier, tapee.as_ref().or(preuve))?;
                if let Some(b) = brouillon {
                    b.ecrire()?;
                }
                match lettre {
                    Preparation::Lettre(p) if p.au_guichet.is_none() => {
                        let finir = finir.take().ok_or_else(sans_suite)?;
                        Ok(TourDuDepot::Fini(finir(&Escalier::Tenue(ctx), fichier, p, tapee.take())))
                    }
                    preparation => Ok(TourDuDepot::Prepare(fichier, preparation)),
                }
            })? {
                TourDuDepot::Fini(t) => return t,
                TourDuDepot::Prepare(fichier, preparation) => (fichier, preparation),
            },
        };
        match preparation {
            Preparation::Lettre(p) => return finir.take().ok_or_else(sans_suite)?(escalier, fichier, p, tapee),
            Preparation::Occupe(declaration) => crate::guichet::attendre(&declaration)?,
            Preparation::ATaper { racine, demande } if tapee.is_none() => {
                tapee = Some(crate::guichet::taper(&racine, &demande)?);
                designe = Some(fichier);
            }
            Preparation::ATaper { .. } => return Err(erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : le mot de passe tapé ne prouve pas l'acte.")),
            Preparation::ALaBoite(apres) => apres_les_bilans = Some((fichier, apres.finir(escalier, |e, _| Err(e))?)),
        }
    }
}

/// Depose une DSN. La seule sortie du moteur qui declare quelque chose. `designer` rend le fichier (`depots::designee`,
/// ou le chemin que le moteur vient d'ecrire) : il se lit tel quel.
///
/// L'ORDRE COMPTE : 1. lire le fichier, apres ses deux controles (`depot::lire_ce_qui_part`) ; 2. verifier que le mode demande colle a la nature codee dedans ;
/// 3. exiger la preuve (reel) ; 4. exiger la REPETITION (reel, `contournement` pour la sortie de secours) ;
/// 5. seulement alors chercher le secret de l'organisme ; 6. deposer ; 7. NOTER, quoi qu'il arrive.
///
/// POSTER, PUIS AGRAFER, PUIS LA SUITE (`deposer`) : la preparation ecrit la lettre (`poster_dsn`) ; le transport la
/// porte ; le recu s'agrafe a la copie ; la suite du depot, et ce que l'appelant en fait (`puis` : sur la compagnie de
/// l'escalier, ou ce qui l'a empechee de se rouvrir, le fichier parti et le depot fait ; `Agrafee::suivre`). Joue, tout
/// cela dans une marche ; au monde, la lettre se porte hors de toute marche, et le recu, puis la suite, prennent chacun
/// la leur. Rend ce que `puis` rend. Un refus avant que rien parte ne fait pas de suite : il se rend tel quel.
///
/// L'ENVIRONNEMENT du point de depot (`production` ou `editeur`) : seul l'outil de l'atelier choisit l'editeur
/// (`atelier::commandes::outils::depot_dsn`), une plate-forme d'ESSAI : un depot REEL n'y a pas de sens et reste refuse
/// ici, car le journal le noterait comme une declaration partie.
#[allow(clippy::too_many_arguments)]
pub fn deposer_dsn<T>(
    escalier: &Escalier,
    designer: impl Fn(&Contexte) -> R<PathBuf>,
    mode: Mode,
    preuve: Option<&Preuve>,
    qui: &str,
    environnement: EnvironnementNetEntreprises,
    forcer: bool,
    contournement: &str,
    puis: impl FnOnce(Result<&Contexte, &Echec>, &Path, R<DepotFait>) -> R<T>,
) -> R<T> {
    let ecrire = |ctx: &Contexte, f: &Path, preuve: Option<&Preuve>| poster_dsn(ctx, f, mode, preuve, qui, environnement, forcer, contournement, None);
    // Ce qui ferme le depot sans lire le fichier se dit avant que la designation ne fabrique les bulletins du mois.
    let designer = |ctx: &Contexte| {
        porte_du_depot_dsn(ctx, mode, environnement)?;
        designer(ctx)
    };
    deposer(escalier, designer, preuve, ecrire, |escalier, fichier, postee, _| {
        postee.porter_et_agrafer().suivre(escalier, |ctx, fait| {
            // UNE DSN PARTIE EN REEL FIGE LE CLASSEMENT DES RUBRIQUES pour le mois d'apres
            // (`engagement::proposees::RubriquesDesPaies::classer`) ; s'il ne se refait pas, le depot reste fait et le dit.
            let fait = fait.map(|mut f| {
                if let (Ok(ctx), Mode::Reel) = (ctx, f.mode) {
                    if let Err(e) = engagement::proposees::RubriquesDesPaies::classer(&ctx.lu) {
                        f.suites.push(format!("Le classement des rubriques ne s'est pas refait : {}", e.phrase.dite_ici()));
                    }
                }
                f
            });
            puis(ctx, &fichier, fait)
        })
    })
}

/// LA PORTE DU DEPOT D'UNE DSN, ou ce qui la ferme sans lire le fichier : le branchement de la compagnie (une demo ne
/// depose rien, `ouvrir_le_depot`), un depot reel hors de la production. `deposer_dsn` la juge avant de designer le
/// fichier (la designation fabrique les bulletins du mois), `poster_dsn` la prend.
fn porte_du_depot_dsn(ctx: &Contexte, mode: Mode, environnement: EnvironnementNetEntreprises) -> R<envois::branchement::Porte> {
    let porte = compagnie::bridage::branchement(&ctx.racine)?.ouvrir_le_depot(Acte::Dsn)?;
    if mode == Mode::Reel && environnement != EnvironnementNetEntreprises::Production {
        return Err(erreur(
            Classe::Refuse,
            socle::cite!("L'environnement '{}' est la plate-forme d'essai de l'editeur : rien n'y est declare. Un depot REEL ne part que sur 'production' ; pour essayer, un depot de test. Rien n'est parti.", environnement),
        ));
    }
    Ok(porte)
}

/// POSTER UNE DSN, dans une marche : tout ce qui se verifie, la copie ecrite, la lettre rendue au guichet, des que sa
/// trace dit ce qu'elle declare (`DeclarationAuGuichet::Dsn`) (`deposer_dsn`). L'essai d'une mensuelle lit son ordre
/// sur les bilans de la plate-forme, en deux temps (`Preparation::ALaBoite`) : `bilans`, ceux que la marche d'apres
/// l'aller a ranges ; aucun, ils se cherchent ici.
#[allow(clippy::too_many_arguments)]
fn poster_dsn(ctx: &Contexte, fichier: &Path, mode: Mode, preuve: Option<&Preuve>, qui: &str, environnement: EnvironnementNetEntreprises, forcer: bool, contournement: &str, bilans: Option<crate::gestes::releve::RelevePosee>) -> R<Preparation> {
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let porte = porte_du_depot_dsn(ctx, mode, environnement)?;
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
    // LA LETTRE AU GUICHET (au monde), par ce qu'elle declare : une lettre de la meme declaration qui attend encore son
    // recu (un autre fichier du meme mois compris, et, pour un signalement reel, tout autre signalement reel de la
    // compagnie) fait attendre celle-ci ; sa marche refaite relit alors le journal, ou ce recu est agrafe, et ce qui suit
    // juge sur lui (la DSN reelle du mois deja partie, `DsnDejaDeposee` ; l'ordre deja pris d'un signalement).
    let declaration = DeclarationAuGuichet::dsn(&ctx.racine, &trace, mode)?;
    let au_guichet = match crate::guichet::au_guichet(&porte, declaration) {
        Ok(a) => a,
        Err(declaration) => return Ok(Preparation::Occupe(declaration)),
    };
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
                socle::cite!(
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
            socle::cite!(
                "{} n'a pas été écrite par le logiciel : ce qu'elle corrige des mois passés ne se lit pas. Rien n'est parti. Déposer la DSN du mois par « Déposer la DSN… » : elle s'écrit alors ici.",
                NomDeFichier::du(&chemin)?
            ),
        ));
    }
    if mode == Mode::Reel {
        let demande = crate::coffre::demande(&ctx.racine, &crate::depots::geste_dsn(trace.nature, le_mois, evenement))?;
        if compagnie::preuve::a_taper(ctx, preuve)? {
            return Ok(Preparation::ATaper { racine: ctx.racine.clone(), demande });
        }
        forme = verifier_preuve(ctx, preuve, &demande)?;
        // PAS DEUX FOIS SANS LE VOULOIR. Une DSN reelle deja partie pour ce mois, et pas refusee, ne repart pas.
        // UN SIGNALEMENT N'EST PAS CONCERNE : plusieurs peuvent partir le meme mois.
        if !trace.est_signalement() {
            let etat_mois = compagnie::etat_dsn::du_mois(ctx, le_mois, nic)?;
            // L'ANNULE-ET-REMPLACE EN REGLE PART SANS QU'ON FORCE RIEN (ses gardes passent toujours).
            let remplace = verifier_depot_remplacement(ctx, compagnie, le_mois, &trace, nic)?;
            if etat_mois.partie() && !remplace && !forcer {
                return Err(dsn_deja_partie(
                    socle::cite!(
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
            crate::etapes::Moteur::nouveau(ctx, compagnie).paie_changee_depuis_l_ecriture(le_mois, &chemin, crate::redire::preuve(ctx)?)?
        };
        if let Some(c) = change {
            return Err(erreur(
                Classe::Refuse,
                socle::cite!(
                    "{} : {}. Rien n'est parti. Réécrire le mois, déposer la nouvelle DSN en test, puis l'envoyer.",
                    NomDeFichier::du(&chemin)?,
                    c
                ),
            ));
        }
        // Et la repetition, en DERNIER des garde-fous.
        repetition = Some(exiger_repetition(&lignes, Acte::Dsn, &chemin, contournement)?);
    }

    let joue = porte.joue();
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
        let mut v = envois::journal::versions_du_mois(ctx, le_mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?, garder)?;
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
    // garde les essais. JAMAIS PLUS BAS QUE L'ORDRE DU FICHIER. LA PLATE-FORME FAIT FOI : ses bilans se cherchent et se
    // rangent avant que l'ordre se lise (`prochain_ordre_de_test`), comme pour un signalement ; un essai fait ailleurs
    // sous le meme SIRET compte alors.
    let essai_de_mensuelle = mode == Mode::Test && !trace.est_signalement();
    // CE QUE L'ORDRE LIT (`prochain_ordre_de_test`) : les bilans recus au mois de constitution, et une mensuelle du mois
    // declare acceptee, dont le bilan a pu arriver des le premier jour de ce mois ; les bilans se cherchent depuis le
    // premier des deux.
    let constitution = if essai_de_mensuelle { Some(trace.constitution.mois_civil()) } else { None };
    // LES BILANS DE L'ESSAI : ranges (`bilans`), ou a chercher, et la preparation s'arrete la ; la marche qui les range
    // la reprend entiere et juge sur ce qu'elle relit, sa place au guichet gardee jusqu'a elle.
    let range = match (bilans, constitution) {
        (Some(range), _) => Some(range),
        (None, None) => None,
        (None, Some(c)) => match crate::gestes::releve::bilans_a_chercher(ctx, environnement, envois::ordre_signalements::depuis_le_mois(le_mois.min(c))?)? {
            None => None,
            Some(a_chercher) => {
                let (fichier, preuve, qui, contournement) = (chemin, preuve.cloned(), qui.to_string(), contournement.to_string());
                let finir: PosterApresLesBilans = Box::new(move |ctx, garde, range| {
                    drop(garde);
                    poster_dsn(ctx, &fichier, mode, preuve.as_ref(), &qui, environnement, forcer, &contournement, range)
                });
                return Ok(Preparation::ALaBoite(Box::new(ApresLaBoite { lu: au_guichet, a_chercher, finir })));
            }
        },
    };
    // Ce qui a empeche de lire la plate-forme, et ce que le rangement des bilans a dit (ses suites sont faites).
    let (pas_lue, du_rangement) = crate::gestes::releve::plateforme_lue(ctx, range)?;
    let ordre_test = match constitution {
        Some(c) => prochain_ordre_de_test(ctx, le_mois, nic, c)?.map(|o| o.max(trace.ordre)),
        None => None,
    };
    // LE DEPOT REEL PART (`envois_en_fond`) ; un essai se suit dans sa boite, qui en attend le compte rendu.
    if mode == Mode::Reel {
        // Un signalement part d'un imprevu, pas de l'etape DSN du mois : son geste reste a sa place.
        let (quoi, place) = if trace.est_signalement() {
            ("Signalement", crate::envois_en_fond::PlaceDeLEnvoi::Ailleurs)
        } else {
            ("DSN", crate::envois_en_fond::PlaceDeLEnvoi::Etape { mois: le_mois, etape: crate::etapes::QuelleEtape::Dsn, part: crate::envois_en_fond::CeQuiPartDeLEtape::Dsn(nic.cloned()) })
        };
        crate::envois_en_fond::partir(ctx, || ce_qui_part(&ctx.racine, &chemin, crate::depots::Quoi::Dsn, place, format!("{} {}", quoi, socle::texte::de(&le_mois.libelle(socle::mois::Graphie::Accentuee)))))?;
    }
    // L'empreinte du fichier lu pour partir (un test est basculé ou renuméroté avant d'être porté), prise ici : la
    // ligne du journal la portera.
    let empreinte = Empreinte::des_octets(&octets).courte();
    let deja = etats::deja_depose(&envois::journal::lu(&ctx.racine)?.lignes, Acte::Dsn, &empreinte);
    let d = envois::depot_acte::Depot { fichier: NomDeFichier::du(&chemin)?, empreinte, mois: le_mois, evenement, mode, qui: qui.to_string(), preuve: forme, repetition, versions, deja };
    let detail = envois::depot_acte::detail_dsn(&d, &trace, &envoye, ordre_test);
    let lettre = envois::depot_acte::lettre_dsn(ctx, porte, &octets, mode, environnement, ordre_test, mdp);
    // Sans plate-forme lue, le journal et les bilans deja archives ont decide : cela se dit, jamais en silence.
    let dit = pas_lue.into_iter().map(|pourquoi| {
        format!(
            "La plate-forme n'a pas pu être consultée ({}) : l'essai est parti {} d'après le journal de ce dossier et les retours déjà archivés, qui ne savent que ce que ce dossier a déposé et relevé. Un essai déposé d'ailleurs sous le même SIRET (l'atelier, un autre poste) a pu prendre cet ordre : la plate-forme le refuserait (B1-208-10). Pour en être sûr : relever les retours, puis redéposer.",
            pourquoi.trim_end_matches('.'),
            match ordre_test {
                Some(n) => format!("en annule-et-remplace à l'ordre {}", n),
                None => "en normale, à l'ordre du fichier".to_string(),
            }
        )
    });
    Ok(Preparation::Lettre(Postee { lettre, racine: ctx.racine.clone(), depot: d, detail, suites: Suites::default(), dit: dit.chain(du_rangement).collect(), au_guichet }))
}

// ----------------------------------------------------------------------- la DPAE

/// Depose une DPAE. Meme ordre, memes regles que la DSN. La DPAE
/// declare des EMBAUCHES, et le journal retient lesquelles (salarie, premier jour).
/// Le client Urssaf est celui du compte de la compagnie, ses identifiants verifies avant que rien parte.
///
/// Comme la DSN (`deposer`), elle poste (`poster_dpae`), le transport la porte, son recu s'agrafe ; sa suite, ou les
/// demandes de taux de PAS de ses embauches s'ecrivent (`preparer_les_demandes`) ; puis elles partent, l'une apres
/// l'autre (`deposer_les_demandes`) ; enfin, ce que l'appelant fait du depot (`puis`), dans la marche de la suite s'il n'y
/// a aucune demande a faire partir, sinon dans une marche apres elles. Jouee, tout cela se fait dans la marche du depot,
/// les demandes comprises. LA DPAE PARTIE NE FAIT JAMAIS ECHOUER SA ROUTE : ce qui n'a pas pu suivre se dit avec elle.
/// Rend ce que `puis` rend.
#[allow(clippy::too_many_arguments)]
pub(crate) fn deposer_dpae<T>(
    escalier: &Escalier,
    designer: impl Fn(&Contexte) -> R<PathBuf>,
    mode: Mode,
    preuve: Option<&Preuve>,
    qui: &str,
    contournement: &str,
    puis: impl FnOnce(Result<&Contexte, &Echec>, &Path, DepotFait) -> R<T>,
) -> R<T> {
    let ecrire = |ctx: &Contexte, f: &Path, preuve: Option<&Preuve>| poster_dpae(ctx, f, mode, preuve, qui, contournement);
    deposer(escalier, designer, preuve, ecrire, |escalier, fichier, postee, tapee| suivre_la_dpae(escalier, fichier, postee, tapee.as_ref().or(preuve), mode, qui, contournement, puis))
}

/// LA SUITE D'UNE DPAE POSTEE (`deposer_dpae`), sur l'escalier : le transport, le recu, les demandes de taux, `puis`.
/// `preuve` : celle sous laquelle elle est partie.
#[allow(clippy::too_many_arguments)]
fn suivre_la_dpae<T>(escalier: &Escalier, fichier: PathBuf, postee: Postee, preuve: Option<&Preuve>, mode: Mode, qui: &str, contournement: &str, puis: impl FnOnce(Result<&Contexte, &Echec>, &Path, DepotFait) -> R<T>) -> R<T> {
    // UN ACTE, UNE PREUVE : la demande de taux part sous celle de la DPAE.
    let meme = match mode {
        Mode::Reel => Some(Preuve { donnee: Some(postee.depot.preuve.clone()), motdepasse: preuve.and_then(|p| p.motdepasse.clone()) }),
        Mode::Test => None,
    }
    .or_else(|| preuve.cloned());
    let racine = postee.racine.clone();
    /// Ce que la marche de la suite laisse : ce que `puis` a rendu, ou les demandes qui restent a faire partir, et `puis`
    /// qui les attend.
    enum Ensuite<T, P> {
        Fait(T),
        Demandes(DepotFait, Demandes, P),
    }
    let ensuite = postee.porter_et_agrafer().suivre(escalier, |ctx, fait| {
        let mut fait = fait?;
        let ctx = match ctx {
            Ok(ctx) => ctx,
            // Sans la compagnie, les demandes de ses embauches ne s'examinent pas : cela se dit, une fois (ses suites ont
            // dit pourquoi), et se note.
            Err(pourquoi) => {
                noter_la_demande_restee(&racine, mode, None, fait.mois, pourquoi.phrase.masquee(), Some(&pourquoi.ne));
                fait.suites.push(DEMANDES_NON_EXAMINEES.to_string());
                return puis(Err(pourquoi), &fichier, fait).map(Ensuite::Fait);
            }
        };
        // Les embauches que la copie agrafee declare ; sans elles, les demandes ne s'examinent pas, et la DPAE partie le dit.
        let Some(dpae) = fait.ligne.dpae() else {
            let defaut = "Défaut du logiciel : le dépôt d'une DPAE n'a pas noté de DPAE.";
            noter_la_demande_restee(&racine, mode, None, fait.mois, PhraseMasquee::mots(defaut), None);
            fait.suites.push(format!("{} {}", DEMANDES_NON_EXAMINEES, defaut));
            return puis(Ok(ctx), &fichier, fait).map(Ensuite::Fait);
        };
        let embauches = &dpae.detail.embauches;
        let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
        let paies = paies_des_embauches(ctx, compagnie, fait.mois, embauches);
        let demandes = preparer_les_demandes(ctx, fait.mois, paies, mode, meme, qui.to_string(), contournement.to_string(), AVEC_LA_DPAE);
        if demandes.restantes.is_empty() {
            fait.suites.extend(demandes.fin());
            return puis(Ok(ctx), &fichier, fait).map(Ensuite::Fait);
        }
        Ok(Ensuite::Demandes(fait, demandes, puis))
    })?;
    match ensuite {
        Ensuite::Fait(t) => Ok(t),
        Ensuite::Demandes(mut fait, demandes, puis) => {
            fait.suites.extend(deposer_les_demandes(escalier, demandes));
            escalier.marche_apres(|ctx| puis(ctx.as_ref().copied(), &fichier, fait))
        }
    }
}

/// POSTER UNE DPAE, dans une marche : tout ce qui se verifie, la copie ecrite, la lettre rendue au guichet, des que ses
/// embauches sont lues (`DeclarationAuGuichet::Dpae`) (`deposer_dpae`).
fn poster_dpae(ctx: &Contexte, fichier: &Path, mode: Mode, preuve: Option<&Preuve>, qui: &str, contournement: &str) -> R<Preparation> {
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    let porte = branchement.ouvrir_le_depot(Acte::Dpae)?;
    let chemin = fichier.to_path_buf();
    let apercu = crate::depots::apercu_depot_dpae(ctx, &chemin)?;
    let octets = crate::depots::lire_octets(&chemin)?;
    let le_mois = apercu.mois.ok_or_else(|| erreur(Classe::Refuse, "Ce fichier ne déclare aucune embauche datée : il ne dit pas son mois. Rien n'est parti."))?;

    if mode == Mode::Reel && apercu.mode != Some(Mode::Reel) {
        return Err(erreur(
            Classe::Refuse,
            socle::cite!(
                "Le fichier porte l'indicateur {} (envoi de test) : déposé en réel, il ne déclarerait rien. Rien n'est parti : envoyez les DPAE du mois par « Envoyer les DPAE… », qui écrit leur fichier lui-même.",
                apercu.indicateur
            ),
        ));
    }

    // PAS DEUX FOIS LA MEME EMBAUCHE : une embauche qu'une DPAE reelle a deja declaree, acceptee et pas refusee
    // (`deja_declaree`), ne repart pas ; elle se declarerait deux fois a l'Urssaf. L'horloge n'ecrit la DPAE que des
    // embauches qui restent a declarer : le fichier du mois, reecrit, ne la porte plus. Refuse avant la preuve.
    let deja: Vec<&str> = apercu.embauches.iter().filter(|e| e.deja_declaree).map(|e| e.nom.as_str()).collect();
    if mode == Mode::Reel && !deja.is_empty() {
        return Err(erreur(
            Classe::Refuse,
            socle::cite!(
                "Déjà déclarée{} en réel : {}. Rien n'est parti : une embauche ne se déclare qu'une fois. Pour celles qui restent à déclarer, écrivez les DPAE du mois de nouveau.",
                if deja.len() > 1 { "s" } else { "" },
                deja.join(", ")
            ),
        ));
    }

    let (mut forme, mut repetition) = (String::new(), None);
    if mode == Mode::Reel {
        let demande = crate::coffre::demande(&ctx.racine, &crate::depots::geste_dpae(Some(le_mois)))?;
        if compagnie::preuve::a_taper(ctx, preuve)? {
            return Ok(Preparation::ATaper { racine: ctx.racine.clone(), demande });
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
            return Err(erreur(Classe::Refuse, socle::cite!("Ces points feraient echouer la connexion MtoM. Rien n'est envoye :\n  {}", soucis.join("\n  "))));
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
    // LA LETTRE AU GUICHET (au monde), par ses embauches : une DPAE qui declare l'une d'elles et attend encore son recu
    // fait attendre celle-ci, et sa marche se refait apres ce recu.
    let paires: Vec<envois::etats::Paire> = embauches.iter().map(|x| (x.salarie.clone(), x.numero.clone())).collect();
    let au_guichet = match crate::guichet::au_guichet(&porte, DeclarationAuGuichet::dpae(&ctx.racine, paires)?) {
        Ok(a) => a,
        Err(declaration) => return Ok(Preparation::Occupe(declaration)),
    };
    // La version de chaque engagement dont l'embauche part : une date d'embauche qui change ensuite le dit.
    let declare = |cle: &IdSalarie, n: &NumeroContrat| embauches.iter().any(|x| x.salarie == *cle && x.numero.as_ref() == Some(n));
    let versions = envois::journal::versions_du_mois(ctx, le_mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?, |cle, n, _| declare(cle, n))?;
    if mode == Mode::Reel {
        let part = crate::envois_en_fond::CeQuiPartDeLEtape::Contrats(embauches.iter().map(|x| (x.salarie.clone(), x.numero.clone())).collect());
        let place = crate::envois_en_fond::PlaceDeLEnvoi::Etape { mois: le_mois, etape: crate::etapes::QuelleEtape::Dpae, part };
        crate::envois_en_fond::partir(ctx, || ce_qui_part(&ctx.racine, &chemin, crate::depots::Quoi::Dpae, place, format!("DPAE {}", socle::texte::de(&le_mois.libelle(socle::mois::Graphie::Accentuee)))))?;
    }
    // L'empreinte de ce qui part, prise ici, sur les octets lus du fichier (avant la bascule d'un test) : la ligne du
    // journal la portera.
    let d = envois::depot_acte::Depot { fichier: NomDeFichier::du(&chemin)?, empreinte: Empreinte::des_octets(&octets).courte(), mois: le_mois, evenement: None, mode, qui: qui.to_string(), preuve: forme, repetition, versions, deja: apercu.deja_depose.clone() };
    let detail = envois::depot_acte::detail_dpae(&d, embauches);
    let lettre = envois::depot_acte::lettre_dpae(porte, mode, contenu, client);
    Ok(Preparation::Lettre(Postee { lettre, racine: ctx.racine.clone(), depot: d, detail, suites: Suites::default(), dit: Vec::new(), au_guichet }))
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
/// Chaque demande poste son depot (`deposer_dsn`) ; la suivante part apres le recu de la precedente
/// (`deposer_les_demandes`). Ici, dans la marche de qui l'appelle, les demandes s'ecrivent.
#[allow(clippy::too_many_arguments)]
pub(crate) fn preparer_les_demandes(ctx: &Contexte, mois: Mois, paies: R<Vec<engagement::calcul::Paie>>, mode: Mode, preuve: Option<Preuve>, qui: String, contournement: String, avec: &'static str) -> Demandes {
    use compagnie::amorcage_demande as ad;
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let en = en_test(mode);
    let racine = ctx.racine.clone();
    let mut s = Demandes { racine, mois, mode, preuve, qui, contournement, avec, en, dit: Vec::new(), restantes: Vec::new(), releve: false, parties: Vec::new(), en_attente: Vec::new() };
    let (paies, lignes) = match paies.and_then(|paies| ad::a_combler(ctx, &paies, declarations::amorcage::EMBAUCHE, false).map(|l| (paies, l))) {
        Ok(x) => x,
        Err(e) => {
            noter_la_demande_restee(&ctx.racine, mode, None, mois, e.phrase.masquee(), Some(&e.ne));
            s.dit.push(format!("La demande de taux de prélèvement à la source n'est pas partie{} : {}", en, e.phrase.dite_ici()));
            return s;
        }
    };
    let (retenues, mut ecartees): (Vec<ad::Ligne>, Vec<ad::Ligne>) = lignes.into_iter().partition(|l| l.pourquoi_pas.is_empty());
    // UNE DEMANDE DE TAUX A LA FOIS PAR SALARIE (`guichet::EnCours::DemandeDeTaux`) : celle qu'une autre demande, ecrite
    // et pas encore conclue, porte deja ne s'ecrit pas une seconde fois ; la marque se pose ici, dans la marche qui ecrit,
    // et tombe quand la demande a conclu (`demander`).
    let mut marques = Vec::new();
    let mut gardees = Vec::new();
    for mut l in retenues {
        match crate::guichet::EnCours::demande_de_taux(&ctx.racine, &l.salarie).map(crate::guichet::Marque::prendre) {
            Ok(Ok(m)) => {
                marques.push(m);
                gardees.push(l);
            }
            Ok(Err(_)) => {
                l.pourquoi_pas = "une demande de taux part déjà pour lui".to_string();
                ecartees.push(l);
            }
            Err(e) => {
                l.pourquoi_pas = e.phrase.dite();
                ecartees.push(l);
            }
        }
    }
    let retenues = gardees;
    // UNE PHRASE PAR RAISON, pas par salarie : la phrase du depot tient dans sa place quel que soit le nombre d'embauches.
    let noms = |v: &[String]| v.join(", ");
    let mut par_raison: Vec<(String, Vec<String>)> = Vec::new();
    for l in &ecartees {
        match par_raison.iter_mut().find(|(r, _)| *r == l.pourquoi_pas) {
            Some((_, v)) => v.push(ctx.nomme(&l.salarie).dit().to_string()),
            None => par_raison.push((l.pourquoi_pas.clone(), vec![ctx.nomme(&l.salarie).dit().to_string()])),
        }
    }
    s.dit = par_raison.iter().map(|(r, v)| format!("Taux de PAS non demandé pour {} : {}.", noms(v), r)).collect();
    if retenues.is_empty() {
        return s;
    }
    // Le fichier s'ecrit reel ; son depot de test le bascule en memoire (`envois::depot::basculer_dsn`).
    // Dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une annee close).
    let ecrits = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois).and_then(|s| {
        s.ecrire(|sorties| ad::ecrire(ctx, compagnie, &paies, &retenues, declarations::amorcage::EMBAUCHE, &documents::PieceDuMois::Amorcage.dossier().sous(sorties), ctx.aujourdhui, Mode::Reel))
    })
    .and_then(|f| ad::noter(ctx, &f).map(|_| f.into_iter().map(|(chemin, _)| chemin).collect::<Vec<PathBuf>>()));
    match ecrits {
        Ok(fichiers) => s.restantes = retenues.into_iter().zip(fichiers).zip(marques).map(|((ligne, fichier), en_cours)| DemandeEcrite { qui: ctx.nomme(&ligne.salarie).dit().to_string(), ligne, fichier, _en_cours: en_cours }).collect(),
        Err(e) => {
            for l in &retenues {
                noter_la_demande_restee(&ctx.racine, mode, Some(&l.salarie), mois, e.phrase.masquee(), Some(&e.ne));
            }
            s.dit.push(format!("La demande de taux de prélèvement à la source n'est pas partie{} : {}", en, e.phrase.dite_ici()));
        }
    }
    s
}

/// LES DEMANDES DE TAUX QUI PARTENT L'UNE APRES L'AUTRE (`preparer_les_demandes`, `deposer_les_demandes`) : celles qui
/// restent, et ce qu'on en sait deja.
pub(crate) struct Demandes {
    /// Le dossier de la compagnie : une demande qui ne peut pas conclure sur la compagnie s'y note restee.
    racine: PathBuf,
    mois: Mois,
    mode: Mode,
    preuve: Option<Preuve>,
    qui: String,
    contournement: String,
    avec: &'static str,
    en: &'static str,
    dit: Vec<String>,
    restantes: Vec<DemandeEcrite>,
    /// Les retours de la journee se relevent une fois.
    releve: bool,
    parties: Vec<String>,
    /// Les demandes dont le reel attend son test, par ce qu'en dit le test : une phrase par raison.
    en_attente: Vec<(&'static str, Vec<String>)>,
}

/// La DSN `f` a-t-elle deja sa repetition conforme ? Un fichier ou un journal qui ne se lit pas se dit.
fn repetition_de_la_dsn(ctx: &Contexte, f: &Path) -> R<etats::Repetition> {
    repetition_du_fichier(&envois::journal::lu(&ctx.racine)?.lignes, Acte::Dsn, f)
}

/// UNE DEMANDE DE TAUX ECRITE, qui attend de partir : sa ligne, son fichier, et le nom de son salarie, lu quand elle
/// s'est ecrite.
pub(crate) struct DemandeEcrite {
    ligne: compagnie::amorcage_demande::Ligne,
    fichier: PathBuf,
    qui: String,
    /// La marque de la demande de son salarie : tant qu'elle n'a pas conclu, aucune autre ne s'ecrit pour lui. Elle seule
    /// depose ce fichier, ecrit dans la marche qui l'a marquee : ce que ses marches d'apres en lisent (son test) ne bouge
    /// que par elle.
    _en_cours: crate::guichet::Marque<crate::guichet::EnCours>,
}

/// LES DEMANDES PARTENT, L'UNE APRES L'AUTRE : chacune part et conclut (`demander`) ; puis la suivante. Rend ce qu'est
/// devenue chaque demande, en une phrase : aucune ne reste sans conclusion.
pub(crate) fn deposer_les_demandes(escalier: &Escalier, mut s: Demandes) -> Vec<String> {
    for d in std::mem::take(&mut s.restantes) {
        demander(escalier, &mut s, &d);
    }
    s.fin()
}

/// LA DEMANDE `d` PART dans son mode, et conclut (`conclure`) : dans la marche de sa suite si elle est partie, sinon dans
/// une marche a elle, sur son refus.
fn demander(escalier: &Escalier, s: &mut Demandes, d: &DemandeEcrite) {
    if let Err(e) = deposer_la_demande(escalier, s, d) {
        escalier.marche_apres(|ctx| conclure(ctx.as_ref().copied(), s, d, Err(e)));
    }
}

/// LE DEPOT DE LA DEMANDE `d`, dans son mode ; partie, elle conclut dans la marche de sa suite (`conclure`). Rend le refus
/// qui l'a retenue avant de partir. En reel, son test d'abord s'il n'est pas fait (un depot de test ne conserve rien,
/// regle 10). Un reel qui attend encore son bilan fait relever les retours de la journee, une fois : le releve qui se
/// refuse est la raison de cette demande restee a faire ; ce qu'il a a dire se dit avec la demande, sauf la conduite apres
/// un signalement refuse : le refus de son test se dit en une phrase (`conclure`), et la conduite se lit sous le bilan,
/// dans l'Historique (`historique_mois`).
fn deposer_la_demande(escalier: &Escalier, s: &mut Demandes, d: &DemandeEcrite) -> R<()> {
    let (mode, preuve, qui, contournement) = (s.mode, s.preuve.clone(), s.qui.clone(), s.contournement.clone());
    let fichier = d.fichier.as_path();
    let designer = |_: &Contexte| Ok(fichier.to_path_buf());
    let production = EnvironnementNetEntreprises::Production;
    if mode == Mode::Reel && escalier.marche(|ctx| repetition_de_la_dsn(ctx, fichier))?.conforme.is_none() {
        deposer_dsn(escalier, designer, Mode::Test, preuve.as_ref(), &qui, production, false, &contournement, |_, _, fait| fait.map(|_| ()))?;
    }
    let part = deposer_dsn(escalier, designer, mode, preuve.as_ref(), &qui, production, false, &contournement, |ctx, _, fait| {
        conclure(ctx, s, d, fait.map(|_| ()));
        Ok(())
    });
    match part {
        Err(e) if mode == Mode::Reel && !s.releve && e.classe == Some(Classe::RepetitionManquante) => {
            s.releve = true;
            let (_, a_dire) = crate::gestes::releve::relever(escalier, envois::releve_retours::PlageDuReleve::derniere_journee()?, false, production, envois::releve_retours::CanalDesRetours::Dsn, None)?;
            s.dit.extend(a_dire.incidents);
            s.dit.extend(a_dire.a_faire);
            deposer_dsn(escalier, designer, mode, preuve.as_ref(), &qui, production, false, &contournement, |ctx, _, fait| {
                conclure(ctx, s, d, fait.map(|_| ()));
                Ok(())
            })
        }
        part => part,
    }
}

/// CE QU'EST DEVENUE LA DEMANDE `d`, sur la compagnie `ctx` ; sans elle (`Err` : ce qui l'a empechee de se rouvrir), ce
/// qui s'en sait se dit, et une demande qui n'est pas partie se note restee, dans le dossier de la compagnie.
fn conclure(ctx: Result<&Contexte, &Echec>, s: &mut Demandes, d: &DemandeEcrite, fait: R<()>) {
    let (mode, mois) = (s.mode, s.mois);
    let (l, fichier, qui_demande) = (&d.ligne, d.fichier.as_path(), d.qui.clone());
    let ctx = match ctx {
        Ok(ctx) => ctx,
        Err(pourquoi) => {
            match fait {
                Ok(_) => {
                    s.parties.push(qui_demande.clone());
                    s.dit.push(format!("Ce qui suit la demande de taux de prélèvement à la source de {} n'a pas pu se faire : {}", qui_demande, pourquoi.phrase.dite_ici()));
                }
                Err(e) => {
                    noter_la_demande_restee(&s.racine, mode, Some(&l.salarie), mois, e.phrase.masquee(), Some(&e.ne));
                    s.dit.push(format!("La demande de taux de prélèvement à la source de {} n'est pas partie{} : {} Elle reste à demander.", qui_demande, s.en, e.phrase.dite_ici()));
                }
            }
            return;
        }
    };
    match fait {
        Ok(_) => s.parties.push(qui_demande),
        // LE REEL QUI ATTEND SON TEST : la demande dit en mots ou en est son test ; ce que le bilan a refuse se lit
        // au journal des depots et dans l'Historique.
        Err(e) if e.classe == Some(Classe::RepetitionManquante) => match repetition_de_la_dsn(ctx, fichier) {
            Ok(r) => {
                let raison = match (&r.conforme, r.ratees.is_empty()) {
                    (None, false) => "son test a été refusé",
                    (Some(_), _) => "son test n'a pas encore de réponse",
                    (None, true) => "son test n'a pas été fait",
                };
                noter_la_demande_restee(&ctx.racine, mode, Some(&l.salarie), mois, PhraseMasquee::mots(raison), Some(&e.ne));
                match s.en_attente.iter_mut().find(|(x, _)| *x == raison) {
                    Some((_, v)) => v.push(qui_demande),
                    None => s.en_attente.push((raison, vec![qui_demande])),
                }
            }
            // Le test qui ne se relit pas se dit, avec ce qui a retenu la demande.
            Err(m) => {
                noter_la_demande_restee(&ctx.racine, mode, Some(&l.salarie), mois, m.phrase.masquee(), Some(&m.ne));
                s.dit.push(format!("La demande de taux de prélèvement à la source de {} n'a pas pu partir : {} Elle reste à faire.", qui_demande, m.phrase.dite_ici()));
            }
        },
        Err(e) => {
            noter_la_demande_restee(&ctx.racine, mode, Some(&l.salarie), mois, e.phrase.masquee(), Some(&e.ne));
            s.dit.push(format!("La demande de taux de prélèvement à la source de {} n'est pas partie{} : {} Elle reste à demander.", qui_demande, s.en, e.phrase.dite_ici()));
        }
    }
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

/// Ce que dit une DPAE partie dont les demandes de taux n'ont pas pu s'examiner (la compagnie ne s'est pas rouverte, ou la
/// ligne de la DPAE manque) : sans examen, on ne sait pas si l'une etait due ; elle ne reste a demander que si elle l'etait.
const DEMANDES_NON_EXAMINEES: &str = "Les demandes de taux de prélèvement à la source de ses embauches n'ont pas pu être examinées : s'il en fallait une, elle reste à demander.";

/// Ce que dit une demande de taux de son mode : rien en reel, « en test » sinon.
fn en_test(mode: Mode) -> &'static str {
    match mode {
        Mode::Reel => "",
        Mode::Test => " en test",
    }
}

/// UNE DEMANDE DE TAUX QUI NE PART PAS, EN REEL, est un defaut du logiciel (Leandre : une demande qui ne peut pas partir
/// doit lui arriver en incident) et se note au journal des incidents : le salarie par sa cle, jamais son nom ni son NIR
/// (aucun quand rien n'etait encore retenu), le mois, la raison. En test, rien ne se note. Une note qui ne s'ecrit pas ne
/// fait rien echouer (la DPAE est partie, et la demande se dit dans la reponse) : elle se dit au journal du moteur. `ne` :
/// ou est ne l'echec qui l'a retenue, quand un echec l'a retenue.
fn noter_la_demande_restee(racine: &Path, mode: Mode, salarie: Option<&IdSalarie>, mois: Mois, raison: PhraseMasquee, ne: Option<&socle::echec::Naissance>) {
    if mode != Mode::Reel {
        return;
    }
    let resume = PhraseMasquee::mots("La demande de taux de prélèvement à la source n'est pas partie : ").puis(raison.clone());
    let trace = compagnie::diagnostic::trace_du_refus(ne, None);
    let note = compagnie::incidents::Note {
        nature: compagnie::incidents::LOGICIEL,
        resume: &resume,
        ou: "demande-de-taux",
        quoi: "demande de taux restée à faire",
        detail: DetailMasque::de(&DemandeDeTauxRestee { salarie, mois, raison }),
        charge: None,
        trace: trace.as_deref(),
        sans_contexte: false,
    };
    if let Err(e) = compagnie::incidents::noter(racine, &note) {
        eprintln!("La demande de taux restée à faire ne se note pas au journal des incidents : {}", e.en_lignes());
    }
}

/// Ce que l'incident d'une demande de taux restee a faire porte a l'editeur.
#[derive(serde::Serialize)]
struct DemandeDeTauxRestee<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    salarie: Option<&'a IdSalarie>,
    mois: Mois,
    raison: PhraseMasquee,
}

/// Les engagements valides de `mois` que nomment les embauches d'une DPAE (`salarie`, `numero`), vus comme des embauches.
/// Ce qui ne se lit pas remonte tel qu'il est : un manque de la compagnie se dit manque, une panne du disque, panne.
fn paies_des_embauches(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, embauches: &[EmbaucheDeclaree]) -> R<Vec<engagement::calcul::Paie>> {
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    // Un mois sans engagement valide n'a aucune embauche declaree.
    let saisie = engagement::etats::saisie_des_valides(ctx, mois, &departs)?;
    let declaree = |p: &engagement::calcul::Paie| {
        embauches.iter().any(|e| e.salarie == p.salarie.id && e.numero.as_ref() == p.engagement.numero.as_ref())
    };
    let mut paies = Vec::new();
    let engagements = saisie.map(|data| engagement::engagements_de_la_saisie(ctx, compagnie, &data)).transpose()?;
    for e in engagements.into_iter().flatten() {
        let p = engagement::embauche(ctx, compagnie, &e)?;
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
    let mut paies = Vec::new();
    for mois in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))?.into_iter().filter(|m| *m >= present) {
        let saisie = engagement::etats::saisie_des_valides(ctx, mois, &departs)?;
        let engagements = saisie.map(|data| engagement::engagements_de_la_saisie(ctx, compagnie, &data)).transpose()?;
        for e in engagements.into_iter().flatten().filter(|e| e.salarie == *salarie) {
            paies.push(engagement::embauche(ctx, compagnie, &e)?);
        }
    }
    Ok(paies)
}
