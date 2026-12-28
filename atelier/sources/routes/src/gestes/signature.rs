//! Les contrats qui partent : `demander-signature` (par courriel, avec le bouton « Je signe »), `contrats-imprimer`
//! (pour une remise en main propre), et les avenants que `demander-signature` fait signer avec eux.
//!
//! Un courriel par salarie, un PDF par courriel (le contrat, ou les avenants), le bouton « Je signe » (un lien `mailto:`
//! vers la boite de la compagnie, objet et corps deja ecrits) et un CODE UNIQUE (`SIG-XXXXXX`) par courriel, garde au
//! journal avec la demande : c'est par lui que la releve des signatures reconnait la reponse. Les messages sont ceux que
//! `signature-apercu` et `avenant-apercu` ont montres : les paies (`ecrire_documents::paies_aux_numeros_declares`), les
//! articles modifies (`avenant-apercu` lui-meme, appele ici), les etats (`signature-apercu`, pour dire ce qui part en rappel).
//!
//! La route lit la charge, ouvre la boite, exige la preuve (le mot de passe du logiciel) et fabrique les apercus
//! (`signature-apercu`, `avenant-apercu`) avant d'appeler ce module ; ici, ce qui reste se verifie avant que rien ne
//! parte, puis les PDF s'ecrivent : rien n'est ecrit sur un refus.
//!
//! Chaque contrat part sous le numero que son engagement porte depuis sa validation (`engagement::numeros`) ; le
//! journal note qu'il est parti.
//!
//! Le moteur fait les pieces (`documents::contrat`) et compose les messages ; `envois` les transporte
//! (`envoi::envoyer_suivi`) et note le depart (`ligne_d_envoi`).

use droit::fiche::{FicheSalarie, Lue as _};
use socle::echec::Classe;
use crate::dossier_salarie::cle_de;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use engagement::calcul::Paie;
use engagement::variables::VariablesDeLaCompagnie;
use droit::contexte::Contexte;
use envois::courriel::Courriel;
use envois::envoi::{self, Message};
use socle::echec::{erreur, R};
use socle::echec::Echec;
use socle::fichiers::{EmpreinteCourte, NomDeFichier};
use socle::html::{html_echapper, mailto};
use socle::texte::capitaliser;
use envois::ligne_d_envoi::{en_liste, noter, noter_echec_d_envoi, par_courriel};
use documents::fiche_questionnaire::{code_au_hasard, CodeDeDemande, SorteDeDemande};
use documents::ModeDeRemise;
use envois::journal::{ActeDuContrat, ArticleModifie, ContratParti, DetailSignature, Ligne, Version};
use socle::date::Jour;
use socle::mois::Mois;
use droit::contexte::IdSalarie;
use engagement::numeros::{numero_dit, NumeroContrat};

/// Un refus ordinaire, avec sa phrase.
fn refus(message: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, message)
}

use droit::marqueurs::Marqueur;

/// LES CLAUSES QUE LE JOURNAL NOTE D'UN PAPIER PARTI (`ContratParti::clauses`), en texte, tel que le PDF les a ecrites :
/// ce que L1242-12 et les conventions mettent au contrat et qui bouge d'une paie a l'autre -- l'emploi, les dates, le
/// lieu, la remuneration. Le texte, pas l'engagement : le papier se refait a l'identique depuis elles
/// (`depart::refaire_le_contrat`, `documents::contrat::remuneration_du_papier`). Ce qui decide d'un avenant compare les champs de l'engagement
/// (`engagement::convenu`), qui ne se deduisent pas de ces marqueurs (les lignes font trois marqueurs ; le
/// numero, la nature, le motif n'en font aucun qui bouge).
const CLAUSES_MODIFIABLES: [Marqueur; 8] = [
    Marqueur::SalarieEmploi,
    Marqueur::ContratDebut,
    Marqueur::ContratFin,
    Marqueur::ContratDatesTravail,
    Marqueur::ContratLieu,
    Marqueur::RemunerationDetail,
    Marqueur::RemunerationBrut,
    Marqueur::RemunerationHorsBrut,
];

// ------------------------------------------------------------------ les textes

const SUJET_SIGNATURE: &str = "Contrat d'engagement {spectacle} - {mois} {annee}";
const SUJET_SIGNATURE_PLURIEL: &str = "Contrats d'engagement - {mois} {annee}";
const PREFIXE_RELANCE: &str = "Rappel - ";
const RAPPEL_RELANCE: &str = "Petit rappel : ta signature n'est pas encore arrivée. C'est le même contrat que la dernière fois.\n\n";
const RAPPEL_RELANCE_PLURIEL: &str = "Petit rappel : ta signature n'est pas encore arrivée. Ce sont les mêmes contrats que la dernière fois.\n\n";
const RAPPEL_RELANCE_AVENANT: &str = "Petit rappel : ta signature n'est pas encore arrivée. C'est le même avenant que la dernière fois.\n\n";
const RAPPEL_RELANCE_AVENANTS: &str = "Petit rappel : ta signature n'est pas encore arrivée. Ce sont les mêmes avenants que la dernière fois.\n\n";
/// Un courriel qui redemande certaines de ses pieces seulement : le rappel les nomme.
const RAPPEL_EN_PARTIE: &str = "Petit rappel pour {pieces} : ta signature n'est pas encore arrivée, c'est la même pièce que la dernière fois.\n\n";

/// LE RAPPEL D'UN COURRIEL, piece par piece : chacune dit si un courriel l'a deja demandee (le journal le dit). Toutes :
/// l'objet porte « Rappel » et le corps le dit ; quelques-unes : le corps les nomme ; aucune : rien. Rend l'objet et
/// le debut du corps.
fn rappel_du_courriel(sujet: String, liste: String, pieces: &[(String, bool)], toutes: &str) -> (String, String) {
    let rappels: Vec<String> = pieces.iter().filter(|(_, r)| *r).map(|(p, _)| p.clone()).collect();
    if rappels.is_empty() {
        (sujet, liste)
    } else if rappels.len() == pieces.len() {
        (format!("{}{}", PREFIXE_RELANCE, sujet), format!("{}{}", toutes, liste))
    } else {
        (sujet, format!("{}{}", envoi::formater(RAPPEL_EN_PARTIE, &[("pieces", et_fr(&rappels))]), liste))
    }
}
const CORPS_SIGNATURE: &str = "Bonjour {prenom},\n\n{contrats}\n\nAvant de signer, lis {exemplaire} en pièce jointe : en signant, tu déclares avoir lu et accepter ce qui y est écrit.\n\nPour {le_signer}, un clic suffit : appuie sur le bouton « Je signe » de ce message, puis envoie la réponse qui s'ouvre, sans la modifier. Si ta messagerie n'affiche pas le bouton, réponds simplement à ce message en écrivant « Je signe » suivi de ce code : {code}\n\nTu recevras aussitôt {exemplaire} signé des deux parties, à conserver.{avant_travail}\n\nSi quelque chose ne correspond pas à ce qui était convenu, dis-le avant de signer plutôt qu'après : c'est plus simple à corriger.\n\nBien à toi,\n{signataire}\n{raison_sociale}\n";
const HTML_SIGNATURE: &str = "<div style=\"font-family:Arial,Helvetica,sans-serif;font-size:15px;line-height:1.5;color:#2C3E50\">\n<p>Bonjour {prenom},</p>\n<p>{contrats}</p>\n<p><b>Avant de signer, lis {exemplaire} en pièce jointe</b> : en signant, tu déclares avoir lu et accepter ce qui y est écrit.</p>\n<p>Pour {le_signer}, un clic suffit : appuie sur le bouton, puis envoie la réponse qui s'ouvre, sans la modifier.</p>\n<p style=\"margin:26px 0\">\n<a href=\"{mailto}\" style=\"display:inline-block;background:#B22222;color:#ffffff;padding:14px 26px;border-radius:6px;text-decoration:none;font-weight:bold;font-size:16px\">Je signe</a>\n</p>\n<p style=\"font-size:13px;color:#555\">Si le bouton ne fait rien, réponds simplement à ce message en écrivant « Je signe » suivi de ce code : <b>{code}</b></p>\n<p>Tu recevras aussitôt {exemplaire} signé des deux parties, à conserver.{avant_travail}</p>\n<p>Si quelque chose ne correspond pas à ce qui était convenu, dis-le avant de signer plutôt qu'après : c'est plus simple à corriger.</p>\n<p>Bien à toi,<br>{signataire}<br>{raison_sociale}</p>\n</div>\n";
pub(crate) const CORPS_REPONSE: &str = "Je soussigné(e) {nom} déclare avoir lu et accepter {quoi}.\n\nCode de signature : {code}\n";

// ------------------------------------------------------------------ les petits outils

/// Un contrat vise par la page : (salarie, debut, numero facultatif).
pub type Cible = (IdSalarie, String, Option<engagement::numeros::NumeroContrat>);

/// LES CONTRATS QUE LA PAGE CHOISIT. La selection est par contrat (`contrats`) : deux contrats du meme salarie qui
/// commencent le meme jour se distinguent par leur numero ; sans numero, elle vaut pour tous ceux de ce salarie a ce
/// debut. `salaries` prend tous les contrats de ces salaries. Rien : tous les contrats du mois.
#[derive(Default)]
pub(crate) struct Choisis {
    pub salaries: Option<Vec<IdSalarie>>,
    pub contrats: Option<Vec<Cible>>,
    /// Les contrats dont le papier ne se refait pas encore (`contrats::ecarter`) : aucun choix ne les reprend.
    pub ecartes: Vec<Cible>,
}

impl Choisis {
    /// Un contrat de `salarie` peut-il en etre ?
    fn regarde(&self, salarie: &IdSalarie) -> bool {
        self.salaries.as_ref().is_none_or(|v| v.is_empty() || v.contains(salarie)) && self.contrats.as_ref().is_none_or(|c| c.iter().any(|x| x.0 == *salarie))
    }
}

/// « du 12/01/2026 au 30/06/2026 », ou « à partir du 12/01/2026 » pour un contrat sans terme.
fn periode_de(p: &Paie) -> String {
    match p.engagement.contrat().fin() {
        Some(f) => format!("du {} au {}", p.engagement.contrat().debut().jj_mm_aaaa(), f.jj_mm_aaaa()),
        None => format!("à partir du {}", p.engagement.contrat().debut().jj_mm_aaaa()),
    }
}

/// CE QUI A ATTEINT LE SALARIE EST PARTI : d'un envoi coupe en route, les versions des seuls salaries servis (les
/// `servis` premiers messages, qui partent dans l'ordre), pour la ligne d'echec du journal.
fn versions_des_servis(versions: &[Version], messages: &[Message<IdSalarie>], servis: usize) -> Vec<Version> {
    let cles: Vec<&IdSalarie> = messages[..servis.min(messages.len())].iter().map(|m| &m.pour).collect();
    versions.iter().filter(|v| cles.contains(&&v.salarie)).cloned().collect()
}

/// `a, b et c`.
fn et_fr(morceaux: &[String]) -> String {
    if morceaux.len() < 2 {
        return morceaux.concat();
    }
    format!("{} et {}", morceaux[..morceaux.len() - 1].join(", "), morceaux[morceaux.len() - 1])
}

/// `signataire` et `raison` des courriels : le prenom d'affichage du signataire (sinon son prenom, capitalise), et
/// le nom d'affichage de la compagnie (sinon sa raison sociale).
pub(crate) fn signataire_et_raison(ctx: &Contexte) -> R<(String, String)> {
    let sg = ctx.entreprise.signataire.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Signataire)?;
    let signataire = match sg.prenom_affichage.portee() {
        Some(p) => p.to_string(),
        None => capitaliser(sg.prenom.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Prenom)?),
    };
    let raison = match ctx.entreprise.nom_affichage.portee() {
        Some(r) => r.to_string(),
        None => ctx.entreprise.raison_sociale.ecrite(&ctx.entreprise, droit::fiche::CaseEntreprise::RaisonSociale)?.to_string(),
    };
    Ok((signataire, raison))
}

/// Le prenom d'affichage, sinon le prenom.
fn prenom_de(sal: &FicheSalarie) -> R<String> {
    match sal.prenom_affichage.portee() {
        Some(p) => Ok(p.to_string()),
        None => sal.prenom.ecrite(&sal, droit::fiche::CaseSalarie::Prenom).map(str::to_string),
    }
}

/// « Prenom Nom » tel que la reponse « Je signe » le dit : `prenom_affichage or prenom`, `nom_affichage or nom`.
fn nom_complet_de(sal: &FicheSalarie) -> R<String> {
    let nom = match sal.nom_affichage.portee() {
        Some(n) => n.to_string(),
        None => sal.nom.ecrite(&sal, droit::fiche::CaseSalarie::Nom).map(str::to_string)?,
    };
    Ok(format!("{} {}", prenom_de(sal)?, nom))
}

/// Ce qu'une phrase dit d'un contrat qui n'a pas de numero (`engagement::numeros::numero_dit`).
const SANS_NUMERO: &str = "(sans numéro)";

/// Ce que le nom d'un fichier porte pour un contrat qui n'a pas de numero.
const SANS_NUMERO_FICHIER: &str = "sans-numero";

/// Le numero d'un contrat tel que le nom d'un fichier le porte : le sien, ou qu'il n'en a pas.
fn numero_de_fichier(n: Option<&NumeroContrat>) -> String {
    match n {
        Some(n) => n.to_string(),
        None => SANS_NUMERO_FICHIER.to_string(),
    }
}

/// Ce que le contrat dit, clause par clause (l'avenant qui le modifiera doit citer l'ancien
/// texte a cote du nouveau). Un contrat qui ne s'ecrit pas se refuse.
pub(crate) fn clauses_du_contrat(ctx: &Contexte, p: &Paie, ent: &droit::contexte::EntrepriseDuDocument) -> R<std::collections::BTreeMap<Marqueur, Option<String>>> {
    let v = documents::contrat::valeurs_de_paie(ctx, ent, p)?;
    Ok(CLAUSES_MODIFIABLES.iter().map(|k| (*k, v.get(k).cloned())).collect())
}

/// Le message d'une demande de signature : le texte, sa version HTML avec le bouton « Je signe », le PDF en piece
/// jointe. `liste` : ce que le courriel dit en premiere ligne ; `quoi` : ce que la reponse « Je signe » declare avoir
/// lu et accepte.
struct Demande<'a> {
    cle: &'a IdSalarie,
    sal: &'a FicheSalarie,
    adresse: &'a str,
    sujet: &'a str,
    liste: &'a str,
    quoi: &'a str,
    le_signer: &'a str,
    exemplaire: &'a str,
    avant_travail: &'a str,
    code: &'a CodeDeDemande,
    expediteur: &'a str,
    signataire: &'a str,
    raison: &'a str,
}

fn message_de_signature(d: &Demande, pieces: Vec<PathBuf>) -> R<Message<IdSalarie>> {
    let prenom = prenom_de(d.sal)?;
    let reponse = envoi::formater(CORPS_REPONSE, &[("nom", nom_complet_de(d.sal)?), ("quoi", d.quoi.to_string()), ("code", d.code.to_string())]);
    let lien = mailto(d.expediteur, &format!("Re: {}", d.sujet), &reponse);
    let champs = |echappe: bool| -> Vec<(&'static str, String)> {
        let e = |s: &str| if echappe { html_echapper(s) } else { s.to_string() };
        vec![
            ("prenom", e(&prenom)),
            ("signataire", e(d.signataire)),
            ("raison_sociale", e(d.raison)),
            ("le_signer", e(d.le_signer)),
            ("expediteur", e(d.expediteur)),
            ("code", e(d.code.texte())),
            ("exemplaire", e(d.exemplaire)),
            ("avant_travail", e(d.avant_travail)),
        ]
    };
    let mut texte = champs(false);
    texte.push(("contrats", d.liste.to_string()));
    let mut html = champs(true);
    html.push(("contrats", html_echapper(d.liste).replace('\n', "<br>")));
    html.push(("mailto", html_echapper(&lien)));
    Ok(Message {
        pour: d.cle.clone(),
        nom: d.sal.nom.ecrite(&d.sal, droit::fiche::CaseSalarie::Nom).map(str::to_string)?,
        destinataire: d.adresse.to_string(),
        sujet: d.sujet.to_string(),
        corps: envoi::formater(CORPS_SIGNATURE, &texte),
        html: Some(envoi::formater(HTML_SIGNATURE, &html)),
        pieces,
    })
}

// ------------------------------------------------------------------ les contrats choisis

/// LES CONTRATS DEJA REVENUS SIGNES, par (salarie, numero) : ceux dont la seule decision dit le contrat signe
/// (`EtatDesPapiers::contrat_signe`, par la meme regle : `engagement::etats::contrat_signe`).
pub(crate) fn contrats_revenus_signes(ctx: &Contexte) -> R<HashSet<envois::etats::Paire>> {
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    Ok(departs.engagements().filter(|(cle, numero)| engagement::etats::contrat_signe(departs.papiers(cle, numero)).is_some()).map(|(cle, numero)| (cle.clone(), Some(numero.clone()))).collect())
}

/// Les contrats choisis parmi `paies`, par salarie, dans l'ordre du mois : `(cle, ses paies, leur rang)`. Seuls partent
/// ceux qui se font signer ici (`engagement::contrat_a_signer`). UN CONTRAT DEJA REVENU SIGNE (`signes`) n'a plus rien a
/// signer : choisi par son salarie ou par le mois, il est ecarte ; vise lui-meme (`contrats`), il refuse la demande.
fn contrats_choisis(ctx: &Contexte, choisis: &Choisis, mois: Mois, paies: &[Paie], signes: &HashSet<envois::etats::Paire>) -> R<ParSalarie> {
    let voulus = &choisis.salaries;
    let cibles = &choisis.contrats;
    // Une cible sans numero vise le contrat de ce salarie qui commence ce jour-la, quel que soit son numero.
    let vise = |c: &Cible, cle: &IdSalarie, p: &Paie| c.0 == *cle && c.1 == p.engagement.contrat().debut().iso() && c.2.as_ref().is_none_or(|n| p.engagement.numero.as_ref() == Some(n));
    let mut par_salarie: ParSalarie = Vec::new();
    for (rang, p) in paies.iter().enumerate() {
        let cle = cle_de(p);
        if !engagement::contrat_a_signer(&ctx.lu, &p.engagement)? {
            continue;
        }
        // Un papier ecarte ne part pas, et n'est pas un contrat qui manque.
        if choisis.ecartes.iter().any(|x| vise(x, &cle, p)) {
            continue;
        }
        if voulus.as_ref().is_some_and(|v| !v.is_empty() && !v.iter().any(|x| *x == cle)) {
            continue;
        }
        if cibles.as_ref().is_some_and(|c| !c.iter().any(|x| vise(x, &cle, p))) {
            continue;
        }
        if signes.contains(&(cle.clone(), p.engagement.numero.clone())) {
            if cibles.is_some() {
                return Err(refus(socle::mots!(
                    "Le contrat n° {} de {} est déjà revenu signé : il n'a plus rien à signer. Rien n'est parti.",
                    numero_dit(p.engagement.numero.as_ref(), "", "", SANS_NUMERO),
                    crate::nom_a_l_ecran(&p.salarie, &cle)
                )));
            }
            continue;
        }
        match par_salarie.iter_mut().find(|(k, _, _)| *k == cle) {
            Some((_, ps, rs)) => {
                ps.push(p.clone());
                rs.push(rang);
            }
            None => par_salarie.push((cle, vec![p.clone()], vec![rang])),
        }
    }
    if let Some(c) = &cibles {
        let mut manquants: Vec<&Cible> = c.iter().filter(|x| !choisis.ecartes.contains(x) && !par_salarie.iter().any(|(k, ps, _)| ps.iter().any(|p| vise(x, k, p)))).collect();
        manquants.sort();
        manquants.dedup();
        if !manquants.is_empty() {
            return Err(refus(socle::mots!(
                "Ces contrats ne sont pas dans la saisie de {} : {}. Rien n'est parti.",
                mois,
                manquants.iter().map(|x| format!("{} au {}{}", x.0, x.1, x.2.iter().map(|n| format!(" (n° {})", n)).collect::<String>())).collect::<Vec<_>>().join(", ")
            )));
        }
    }
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, par_salarie.iter().flat_map(|(_, ps, _)| ps).map(|p| p.engagement.contrat().debut()).min(), None, par_salarie.iter().flat_map(|(_, ps, _)| ps).filter_map(|p| p.spectacle.as_ref()).map(|s| &s.cle))?;
    controler_contrat(ctx, par_salarie.iter().map(|(cle, ps, _)| (cle, &ps[0].salarie.champs, ps.iter().map(|p| p.engagement.contrat().debut()).min())))?;
    Ok(par_salarie)
}

/// CE QUE LE CONTRAT EXIGE DES FICHES (`exige_par` de `champs-base.json`, la liste que « Pour demarrer » lit), pour la
/// compagnie et ces `salaries` (`(cle, fiche, premier jour ou elle se lit)`) : tout ce qui manque, d'un coup, avant d'ecrire le moindre PDF. Un
/// avenant est un contrat : il passe par le meme controle. Une valeur a saisir de nouveau qu'il porte le refuse aussi
/// (`Contexte::exiger_lisible`).
fn controler_contrat<'a>(ctx: &'a Contexte, salaries: impl Iterator<Item = (&'a IdSalarie, &'a droit::fiche::ChampsSalarie, Option<Jour>)>) -> R<()> {
    use droit::cases_des_fiches::FicheAJuger;
    let mut fiches: Vec<(FicheAJuger<'_>, droit::fiche::OuRemplir)> = vec![(FicheAJuger::Entreprise(&ctx.entreprise), droit::fiche::OuRemplir::Entreprise)];
    for (cle, s, depuis) in salaries {
        ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, depuis, [cle], None)?;
        fiches.push((FicheAJuger::Salarie(s), droit::fiche::OuRemplir::Salarie { cle: cle.clone(), nom: crate::nom_a_l_ecran(s, cle) }));
    }
    match droit::cases_des_fiches::refus_des_manques(droit::cases_des_fiches::ActeExigeant::Contrat, &fiches, &[])? {
        Some(m) => Err(m),
        None => Ok(()),
    }
}

/// Le controle du contrat (`controler_contrat`) pour ces avenants : la fiche de chaque salarie qui en recoit un.
pub(crate) fn controler_avenants(ctx: &Contexte, avenants: &[(IdSalarie, Vec<UnAvenant>)]) -> R<()> {
    controler_contrat(ctx, avenants.iter().filter_map(|(k, _)| ctx.salaries.get(k).map(|s| (k, &s.champs, Some(ctx.aujourdhui)))))
}

/// Le contrat tel qu'il part, pour le journal : qui, quand, sous quel numero, dans quel fichier, et ce qu'il dit, clause
/// par clause, et le modele qu'il suit (`modele`, son empreinte, `modeles_figes`). La version de l'engagement sur
/// laquelle il part, la ligne du journal la porte (`journal::versions_des_contrats`).
fn entree_du_contrat(p: &Paie, cle: &IdSalarie, pdf: &std::path::Path, titre: &str, mois: Mois, modele: EmpreinteCourte, clauses: std::collections::BTreeMap<Marqueur, Option<String>>, pages: droit::fiche::PagesDuContrat) -> R<ContratParti> {
    Ok(ContratParti {
        salarie: cle.clone(),
        contrat: p.engagement.contrat(),
        numero: p.engagement.numero.clone(),
        fichier: NomDeFichier::du(pdf)?,
        spectacle: Some(titre.to_string()),
        mois,
        acte: None,
        avenant: None,
        remplace: None,
        effet: None,
        modifie: None,
        modifications: None,
        clauses: Some(clauses),
        code: None,
        adresse: None,
        relance: None,
        empreinte: None,
        message: None,
        ailleurs: false,
        modele: Some(modele),
        pages: Some(pages),
    })
}

/// LES MODELES QUE SUIVENT CES CONTRATS QUI PARTENT (`modeles_contrat::du_contrat`), chacun fige avec la compagnie : les
/// modeles, et leurs empreintes, que le journal note.
fn modeles_figes(ctx: &Contexte, ps: &[Paie]) -> R<(Vec<documents::contrat_ecrit::ModeleDuContrat>, Vec<EmpreinteCourte>)> {
    let mut modeles = Vec::new();
    let mut figes = Vec::new();
    for p in ps {
        let m = crate::modeles_contrat::du_contrat(ctx, p)?;
        figes.push(crate::modeles_contrat::figer(ctx, &m)?);
        modeles.push(m);
    }
    Ok((modeles, figes))
}

/// Le nom du PDF des contrats d'un salarie : `Contrat_<cle>_<numero>_<mois>.pdf`, `Contrats_..._<n1>+<n2>_...` quand il en
/// porte plusieurs (une page par contrat).
fn nom_du_pdf(cle: &IdSalarie, ps: &[Paie], etiq: &str, suffixe: &str) -> R<NomDeFichier> {
    let numeros: Vec<String> = ps.iter().map(|p| numero_de_fichier(p.engagement.numero.as_ref())).collect();
    NomDeFichier::lire(&format!(
        "{}{}_{}_{}_{}{}.pdf",
        documents::SorteDePieceProduite::Contrat.prefixe(),
        if ps.len() > 1 { "s" } else { "" },
        cle,
        numeros.join("+"),
        etiq,
        suffixe
    ))
}

// ------------------------------------------------------------------ contrats-imprimer
/// LE PDF A IMPRIMER : les pieces `pieces`, dans leur ordre, reunies en un seul fichier `Impression_<quoi>_<etiq>.pdf`,
/// dans le dossier de sa sorte sous les sorties du mois `sorties` (une impression d'un mois remplace la precedente : les
/// pieces parties gardent chacune leur fichier).
pub(crate) fn reunir_pour_imprimer(sorties: &std::path::Path, quoi: &str, etiq: &str, pieces: &[std::path::PathBuf]) -> R<std::path::PathBuf> {
    let octets = documents::fabrique::fusion_pieces(&pieces.iter().map(|p| (p.clone(), None)).collect::<Vec<_>>())?;
    let dossier = documents::PieceDuMois::Impression.dossier().sous(sorties);
    let f = dossier.join(format!("{}{}_{}.pdf", documents::SorteDePieceProduite::Impression.prefixe(), quoi, etiq));
    // Un mois dont seul un avenant s'imprime n'a pas encore son dossier d'envoi.
    std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    std::fs::write(&f, octets).map_err(|e| socle::echec::du_disque(&f, &e).reclasser(Classe::Disque))?;
    Ok(f)
}

/// LE PDF A IMPRIMER `impression` (`reunir_pour_imprimer`), par la porte des sorties du mois (la copie d'un mois d'une
/// annee close). Les contrats et les documents d'un mois s'impriment ainsi.
pub(crate) fn pdf_a_imprimer(ctx: &Contexte, impression: &std::path::Path) -> R<socle::ecran::PdfAImprimer> {
    Ok(socle::ecran::PdfAImprimer::de(documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, impression)?))
}

/// Ce que rend `contrats_imprimer` : chaque piece partie (son chemin, relatif a la compagnie : il s'ouvre par la porte
/// des sorties du mois), le PDF a imprimer (`pdf_a_imprimer`), les contrats et les
/// avenants partis tels que le journal les note.
#[derive(Debug, serde::Serialize)]
pub(crate) struct Impression {
    pub fichiers: Vec<socle::fichiers::CheminRelatif>,
    #[serde(skip)]
    pub pdf: std::path::PathBuf,
    pub contrats: Vec<ContratParti>,
    pub avenants: Vec<ContratParti>,
}

/// La route `contrats-imprimer` : les contrats choisis (comme `demander-signature` ; `None` : aucun) et les avenants
/// choisis (`avenants`, deja verifies par la route), chacun dans son PDF dans `sorties/<mois>/envoi/` (la piece partie de
/// chacun : un PDF de contrats par salarie, un PDF par avenant), et tous reunis en un seul PDF a imprimer (`impression`),
/// a remettre en main propre. L'IMPRESSION EST UN DEPART : chaque contrat y part sous son numero, chaque avenant sous le
/// sien, et le journal le note (`contrat-signature`, `remise` ; une ligne pour les contrats, une pour les avenants) ;
/// ce qui revient signe se note ensuite d'un clic (`contrat-recu`). Un papier deja parti
/// (`ressortis`, signe ou plus a signer) y entre tel quel, en copie : ni refait, ni note. Rien ne quitte le poste : aucun mot
/// de passe. `qui` : la ligne du journal.
pub(crate) fn contrats_imprimer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, choisis: Option<&Choisis>, avenants: &[(IdSalarie, Vec<UnAvenant>)], ressortis: &[crate::contrats::PapierRessorti], qui: &str) -> R<Impression> {
    let mut copies: Vec<std::path::PathBuf> = Vec::new();
    for p in ressortis {
        // Deux contrats d'un salarie partis dans le meme PDF ne s'impriment qu'une fois.
        if !copies.contains(&p.fichier) {
            copies.push(p.fichier.clone());
        }
    }
    if choisis.is_none() && avenants.is_empty() && !copies.is_empty() {
        let pdf = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|s| reunir_pour_imprimer(s, "contrats", &mois.etiquette(), &copies))?;
        return Ok(Impression { fichiers: Vec::new(), pdf, contrats: Vec::new(), avenants: Vec::new() });
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (data, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois, engagement::etats::DeQui::DeCeuxCi(&|s| choisis.is_some_and(|c| c.regarde(s))), &departs)?;
    let s_mois = data.mois;
    // Sans contrats choisis, seuls les avenants s'impriment.
    let signes = contrats_revenus_signes(ctx)?;
    let par_salarie: ParSalarie = choisis.map(|c| contrats_choisis(ctx, c, mois, &paies, &signes)).transpose()?.into_iter().flatten().collect();
    if par_salarie.is_empty() && avenants.is_empty() {
        return Err(refus(socle::mots!("Aucun contrat à imprimer pour {}.", mois)));
    }
    controler_avenants(ctx, avenants)?;
    // Un contrat parti, pas signe et change depuis se refait : imprime, il annule et remplace celui qui est parti.
    let (remplacements, _) = remplacements_de(ctx, compagnie, mois, &par_salarie)?;
    // Les contrats et le PDF a imprimer s'ecrivent dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de
    // l'exercice d'une annee close).
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, s_mois)?;
    let etiq = s_mois.etiquette();
    let ent = documents::avenant::ent_du_mois(ctx, s_mois);
    let (mut fichiers, contrats) = sorties.ecrire(|s| {
        let dossier = documents::PieceDuMois::Contrat.dossier().sous(s);
        let (mut fichiers, mut contrats) = (Vec::new(), Vec::new());
        for (cle, ps, _) in &par_salarie {
            let remplace = ps.iter().any(|p| remplace_un_contrat(&remplacements, cle, p));
            let pdf = dossier.join(nom_du_pdf(cle, ps, &etiq, if remplace { "_remplace" } else { "" })?);
            let (modeles, figes) = modeles_figes(ctx, ps)?;
            documents::fabrique::ecrire_pdf(&documents::contrat::description(ctx, ps, &modeles, &ent, &remplacements, &[], documents::contrat::Pages::du_jour(&ent))?, &pdf)?;
            for (p, fige) in ps.iter().zip(figes) {
                let mut c = entree_du_contrat(p, cle, &pdf, &p.titre()?, s_mois, fige, clauses_du_contrat(ctx, p, &ent)?, documents::contrat::pages_du_contrat(&ent))?;
                marquer_le_remplacement(&mut c, &remplacements, cle, p);
                contrats.push(c);
            }
            fichiers.push(pdf);
        }
        Ok((fichiers, contrats))
    })?;
    let mut saisies: HashMap<(Mois, IdSalarie), Vec<Paie>> = HashMap::new();
    let mut lignes_avenants: Vec<ContratParti> = Vec::new();
    for (salarie, aa) in avenants {
        for a in aa {
            let (pdf, c, _) = avenant_ecrit(ctx, compagnie, salarie, a, &mut saisies, &departs)?;
            fichiers.push(pdf);
            lignes_avenants.push(c);
        }
    }
    let impression = sorties.ecrire(|s| reunir_pour_imprimer(s, "contrats", &etiq, &[fichiers.as_slice(), copies.as_slice()].concat()))?;
    let le_mois = Some(mois);
    if !contrats.is_empty() {
        let detail = DetailSignature { contrats: contrats.clone(), remise: ModeDeRemise::Imprime, expediteur: None, relance: None, acte: None, partis: None, echec_a: None };
        let versions = envois::journal::versions_des_contrats(ctx, &contrats)?;
        let reponse = format!("{} contrat(s) imprime(s) pour une remise en main propre", contrats.len());
        noter(ctx, Ligne::ContratSignature(par_courriel(le_mois, qui, true, "", &reponse, detail, Some(versions))))?;
    }
    if !lignes_avenants.is_empty() {
        let detail = DetailSignature { contrats: lignes_avenants.clone(), remise: ModeDeRemise::Imprime, expediteur: None, relance: None, acte: Some(ActeDuContrat::Avenant), partis: None, echec_a: None };
        let versions = envois::journal::versions_des_contrats(ctx, &lignes_avenants)?;
        let reponse = format!(
            "{} imprime(s) pour une remise en main propre",
            lignes_avenants.iter().map(|c| format!("avenant n° {} au contrat {}", numero_dit(c.avenant, "", "", SANS_NUMERO), numero_dit(c.numero.as_ref(), "", "", SANS_NUMERO))).collect::<Vec<_>>().join("; ")
        );
        noter(ctx, Ligne::ContratSignature(par_courriel(le_mois, qui, true, "", &reponse, detail, Some(versions))))?;
    }
    let rendu = |p: &std::path::Path| documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, p);
    Ok(Impression { fichiers: fichiers.iter().map(|p| rendu(p)).collect::<R<_>>()?, pdf: impression, contrats, avenants: lignes_avenants })
}

// ------------------------------------------------------------------ le contrat refait

/// Chaque contrat qui se refait, (salarie, debut, son numero) -> le numero et le jour du contrat parti qu'il annule et
/// remplace (`documents::contrat::description` l'ecrit en tete).
type Remplacements = Vec<((IdSalarie, Jour, NumeroContrat), (String, Jour))>;

/// LES CONTRATS QUI SE REFONT parmi ceux qui partent : partis, pas signes, et changes depuis (`AFaire::Contrat`,
/// `etapes::etats_des_papiers`) ; le nouveau annule et remplace le dernier parti (`envois::etats::contrat_parti`). Un
/// contrat sans numero n'a rien qui le designe : il ne se refait pas, il part. Rend aussi ceux dont le contrat remplace
/// a ete remis en main propre, pas envoye (`Remis`, ce que le message en dit).
fn remplacements_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, par_salarie: &ParSalarie) -> R<(Remplacements, Remis)> {
    let papiers = crate::etapes::etats_des_papiers(ctx, compagnie, mois)?;
    let (mut out, mut remis) = (Vec::new(), Vec::new());
    for (k, ps, _) in par_salarie {
        for p in ps {
            let Some(propre) = p.engagement.numero.as_ref() else { continue };
            // Le contrat qui se refait, et le contrat parti qui attend tant qu'il ne l'est pas (`EtatDesPapiers::attend`).
            let Some(Ok(etat)) = papiers.get(&(k.clone(), propre.clone())) else { continue };
            let (engagement::etats::AFaire::Contrat, Some(attend)) = (&etat.a_faire, etat.attend.as_ref()) else { continue };
            let cle = (k.clone(), p.engagement.contrat().debut(), propre.clone());
            if !attend.par_courriel {
                remis.push(cle.clone());
            }
            out.push((cle, (propre.to_string(), attend.le.jour())));
        }
    }
    Ok((out, remis))
}

/// Les contrats refaits dont celui qu'ils remplacent a ete remis en main propre : (salarie, debut, numero).
type Remis = Vec<(IdSalarie, Jour, NumeroContrat)>;

/// Le contrat de la paie `p` du salarie `cle` en remplace-t-il un autre ?
fn remplace_un_contrat(r: &Remplacements, cle: &IdSalarie, p: &Paie) -> bool {
    remplace_de(r, cle, p).is_some()
}

/// Le contrat que celui de la paie `p` annule et remplace : son numero dit et son jour.
fn remplace_de<'a>(r: &'a Remplacements, cle: &IdSalarie, p: &Paie) -> Option<&'a (String, Jour)> {
    let (debut, numero) = (p.engagement.contrat().debut(), p.engagement.numero.as_ref()?);
    r.iter().find(|((s, d, n), _)| s == cle && *d == debut && n == numero).map(|(_, x)| x)
}

/// CE QUE LE MESSAGE DIT DU CONTRAT REFAIT, pour que le salarie sache lequel signer : « Ce contrat remplace celui envoyé
/// le 03/12 : c'est celui-ci qu'il faut signer. » (« remis le », s'il a ete remis en main propre, `remis`) ; un par
/// contrat refait quand le message en porte plusieurs.
fn remplacements_dits(r: &Remplacements, remis: &Remis, cle: &IdSalarie, ps: &[Paie]) -> Vec<String> {
    ps.iter()
        .filter_map(|p| remplace_de(r, cle, p).map(|(_, le)| (p, le)))
        .map(|(p, le)| {
            let (debut, numero) = (p.engagement.contrat().debut(), p.engagement.numero.as_ref());
            let comment = if remis.iter().any(|(s, d, n)| s == cle && *d == debut && Some(n) == numero) { "remis" } else { "envoyé" };
            if ps.len() == 1 {
                format!("Ce contrat remplace celui {} le {} : c'est celui-ci qu'il faut signer.", comment, le.jj_mm())
            } else {
                format!("Le contrat n° {} remplace celui {} le {} : c'est celui-ci qu'il faut signer.", numero_dit(numero, "", "", SANS_NUMERO), comment, le.jj_mm())
            }
        })
        .collect()
}

/// Le journal dit du contrat refait ce qu'il est (`remplace`) et lequel il remplace : celui parti sous le meme numero.
fn marquer_le_remplacement(c: &mut ContratParti, r: &Remplacements, cle: &IdSalarie, p: &Paie) {
    if remplace_un_contrat(r, cle, p) {
        c.acte = Some(ActeDuContrat::Remplace);
        c.remplace = p.engagement.numero.clone();
    }
}

// ------------------------------------------------------------------ demander-signature

/// Ce que rend `demander_signature` : les adresses servies, les contrats partis tels que le journal les note, et ce que
/// la demande dit des contrats qui ne partent pas (leur salarie n'a pas de courriel).
#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct ContratsEnvoyes {
    pub partis: Vec<droit::fiche::Courriel>,
    pub contrats: Vec<ContratParti>,
    pub avertissements: Vec<String>,
}

/// Envoie a chaque salarie son contrat, avec le bouton « Je signe ».
///
/// UN CONTRAT PARTI, PAS SIGNE ET CHANGE DEPUIS se refait EN ENTIER (`remplacements_de`), quelle que soit sa date de
/// debut : le nouveau annule et remplace celui qui est parti (une phrase en tete du PDF, une dans le message), et il
/// n'est jamais un rappel. UN CONTRAT QU'UN COURRIEL A DEJA DEMANDE (le journal le dit, `DemandeDeSignature::rappel`) repart TEL
/// QUEL, en rappel : objet « Rappel », une ligne de rappel, et le journal le dit, contrat par contrat ; ce qu'un rappel
/// refuse, `verifier_demande` le dit avant le mot de passe.
///
/// LA SELECTION EST PAR CONTRAT, pas par salarie (`contrats`). `salaries` reste accepte (tous les contrats de ces
/// salaries). UN COURRIEL PAR SALARIE, UN PDF PAR COURRIEL, tous ses contrats dedans (une page par contrat), ecrit
/// dans `sorties/<mois>/envoi/` avec les MEMES numeros que le fichier groupe.
pub(crate) fn demander_signature(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &DemandeDeSignature, client: &mut dyn Courriel) -> R<ContratsEnvoyes> {
    let mois = d.mois;
    // Chaque contrat sous le numero qu'il porte, ou celui qui lui serait donne : c'est celui-la qui part.
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (data, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois, engagement::etats::DeQui::DeCeuxCi(&|s| d.choisis.regarde(s)), &departs)?;
    let s_mois = data.mois;
    // Le contrat s'ecrit dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une annee
    // close).
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, s_mois)?;
    let etiq = s_mois.etiquette();

    let (an, nom_mois) = (s_mois.annee(), s_mois.nom(socle::mois::Graphie::Accentuee));
    let ent = documents::avenant::ent_du_mois(ctx, s_mois);
    // UN SALARIE SANS COURRIEL n'empeche pas les autres : son contrat ne part pas par courriel, il s'imprime ; les
    // autres partent. Les adresses se lisent avant d'ecrire le moindre PDF : un refus ne laisse rien sur le disque.
    let (par_salarie, noms_sans) = avec_et_sans_courriel(d.contrats(ctx, &paies)?)?;

    let (remplacements, remis) = remplacements_de(ctx, compagnie, mois, &par_salarie)?;

    let (signataire, raison) = signataire_et_raison(ctx)?;
    let expediteur = droit::fiche::Courriel::lire(&client.compte().to_lowercase())?;
    let mut messages: Vec<Message<IdSalarie>> = Vec::new();
    let mut contrats: Vec<ContratParti> = Vec::new();
    for (cle, ps, _) in &par_salarie {
        let sal = &ps[0].salarie;
        let adresse = droit::fiche::Courriel::lire(&sal.email.ecrite(&sal, droit::fiche::CaseSalarie::Email).map(str::to_string)?.trim().to_lowercase())?;
        let code = code_au_hasard(SorteDeDemande::Signature).map_err(|m| m.reclasser(Classe::Disque))?;
        // Le contrat qui en remplace un autre porte son propre nom : le PDF parti avant lui reste sur le disque.
        let (modeles, figes) = modeles_figes(ctx, ps)?;
        let remplace = ps.iter().any(|p| remplace_un_contrat(&remplacements, cle, p));
        let pdf = sorties.ecrire(|s| {
            let pdf = documents::PieceDuMois::Contrat.dossier().sous(s).join(nom_du_pdf(cle, ps, &etiq, if remplace { "_remplace" } else { "" })?);
            documents::fabrique::ecrire_pdf(&documents::contrat::description(ctx, ps, &modeles, &ent, &remplacements, &[], documents::contrat::Pages::du_jour(&ent))?, &pdf)?;
            Ok(pdf)
        })?;
        // Le PDF tel qu'il part : son exemplaire contresigne commencera par ces octets-la (`depart::contresigner`).
        let empreinte = envois::journal::empreinte_fichier(&pdf).map_err(|m| m.reclasser(Classe::Disque))?;
        let mut spectacles: Vec<String> = Vec::new();
        let mut titres: Vec<String> = Vec::new();
        for p in ps {
            let t = p.titre()?;
            if !spectacles.contains(&t) {
                spectacles.push(t.clone());
            }
            titres.push(t);
        }
        let sujet_de = |spectacle: &str| envoi::formater(SUJET_SIGNATURE, &[("spectacle", spectacle.to_string()), ("mois", nom_mois.to_string()), ("annee", an.to_string())]);
        let du_au = |p: &Paie, titre: &str| -> R<String> { Ok(format!("{}, {}", titre, periode_de(p))) };
        let numero_de = |p: &Paie| numero_dit(p.engagement.numero.as_ref(), "", "", SANS_NUMERO);
        let (mut sujet, mut liste, le_signer, quoi, exemplaire);
        if ps.len() == 1 {
            let p = &ps[0];
            // Le contrat d'un spectacle se nomme par lui ; celui d'un permanent par sa nature (`contrat_ecrit.nom`).
            let nom_c = p.engagement.nat()?.nom_du_contrat();
            let pour = if p.spectacle.is_some() { format!(" pour {}", titres[0]) } else { String::new() };
            sujet = if p.spectacle.is_some() { sujet_de(&titres[0]) } else { format!("{} - {} {}", capitaliser(&nom_c), nom_mois, an) };
            liste = format!("Tu trouveras ci-joint ton {}{}, {}.", nom_c, pour, periode_de(p));
            le_signer = "le signer";
            quoi = format!("le {} n° {}{}, {}", nom_c, numero_de(p), pour, periode_de(p));
            exemplaire = "ton contrat";
        } else {
            sujet = if spectacles.len() == 1 {
                sujet_de(&spectacles[0])
            } else {
                envoi::formater(SUJET_SIGNATURE_PLURIEL, &[("mois", nom_mois.to_string()), ("annee", an.to_string())])
            };
            let mut lignes = Vec::new();
            for (p, t) in ps.iter().zip(&titres) {
                lignes.push(format!("  - {}", du_au(p, t)?));
            }
            liste = format!("Tu trouveras ci-joint tes {} contrats d'engagement, dans un seul document (un par page) :\n{}", ps.len(), lignes.join("\n"));
            le_signer = "les signer";
            let mut morceaux = Vec::new();
            for (p, t) in ps.iter().zip(&titres) {
                morceaux.push(format!("n° {} pour {}, {}", numero_de(p), t, periode_de(p)));
            }
            quoi = format!("les contrats d'engagement suivants : {}", morceaux.join(" ; "));
            exemplaire = "tes contrats";
        }
        let rappels: Vec<bool> = ps.iter().map(|p| d.rappel(cle, p.engagement.numero.as_ref())).collect();
        let pieces: Vec<(String, bool)> = ps.iter().zip(&rappels).map(|(p, r)| (format!("le contrat n° {}", numero_de(p)), *r)).collect();
        (sujet, liste) = rappel_du_courriel(sujet, liste, &pieces, if ps.len() == 1 { RAPPEL_RELANCE } else { RAPPEL_RELANCE_PLURIEL });
        for dit in remplacements_dits(&remplacements, &remis, cle, ps) {
            liste.push_str(&format!("\n\n{}", dit));
        }
        let message = message_de_signature(
            &Demande {
                cle,
                sal,
                adresse: &adresse,
                sujet: &sujet,
                liste: &liste,
                quoi: &quoi,
                le_signer,
                exemplaire,
                avant_travail: " Le contrat doit être signé avant le début du travail.",
                code: &code,
                expediteur: &expediteur,
                signataire: &signataire,
                raison: &raison,
            },
            vec![pdf.clone()],
        )?;
        messages.push(message);
        for (((p, t), fige), rappel) in ps.iter().zip(&titres).zip(figes).zip(&rappels) {
            let mut c = entree_du_contrat(p, cle, &pdf, t, s_mois, fige, clauses_du_contrat(ctx, p, &ent)?, documents::contrat::pages_du_contrat(&ent))?;
            // Ce qu'il faut pour reconnaitre la reponse : le code, et l'adresse dont elle doit venir.
            c.code = Some(code.clone());
            c.adresse = Some(adresse.clone());
            c.relance = Some(*rappel);
            c.empreinte = Some(empreinte.clone());
            marquer_le_remplacement(&mut c, &remplacements, cle, p);
            contrats.push(c);
        }
    }

    if messages.is_empty() {
        return Err(refus(aucun_contrat_a_envoyer(mois)));
    }
    // La version de l'engagement sur laquelle chaque contrat part, lue avant l'envoi.
    let versions = envois::journal::versions_des_contrats(ctx, &contrats)?;
    let mut identifiants: Vec<envoi::IdDeCourriel> = Vec::new();
    crate::envois_en_fond::partir(ctx, || {
        let part = crate::envois_en_fond::CeQuiPartDeLEtape::Contrats(contrats.iter().map(|c| (c.salarie.clone(), c.numero.clone())).collect());
        Ok(crate::envois_en_fond::EnvoiQuiPart {
            quoi: contrats_et_avenants(contrats.len(), d.avenants_ensuite),
            place: crate::envois_en_fond::PlaceDeLEnvoi::Etape { mois, etape: crate::etapes::QuelleEtape::Signature, part },
            refaire: Some(crate::etapes::refaire_la_signature(mois)),
            avertissements: Vec::new(),
        })
    })?;
    let partis = match envoi::envoyer_suivi(&messages, &expediteur, client, Some(&mut identifiants), None) {
        Ok(p) => p,
        Err(e) => {
            let servis = versions_des_servis(&versions, &messages, e.partis.len());
            let detail = DetailSignature { contrats: contrats.clone(), remise: ModeDeRemise::Courriel, expediteur: None, relance: None, acte: None, partis: None, echec_a: None };
            noter_echec_d_envoi(ctx, Ligne::ContratSignature, Some(mois), "interface", &e.partis, &e.echoue, &e.echec.phrase, detail, Some(servis))?;
            return Err(e.echec);
        }
    };
    // L'identifiant de chaque message parti, sur chacun de ses contrats : la releve l'ecarte de ses candidats.
    for c in contrats.iter_mut() {
        c.message = messages.iter().zip(&identifiants).find(|(m, _)| m.pour == c.salarie).map(|(_, i)| i.clone());
    }
    let n_rappels = contrats.iter().filter(|c| c.relance == Some(true)).count();
    let detail = DetailSignature { contrats: contrats.clone(), remise: ModeDeRemise::Courriel, expediteur: Some(expediteur.clone()), relance: Some(n_rappels == contrats.len()), acte: None, partis: None, echec_a: None };
    let reponse = match n_rappels {
        0 => format!("{} contrat(s) envoyé(s) à la signature", contrats.len()),
        n if n == contrats.len() => format!("{} contrat(s) relancé(s) à la signature", n),
        n => format!("{} contrat(s) envoyé(s) à la signature, dont {} relancé(s)", contrats.len(), n),
    };
    noter(ctx, Ligne::ContratSignature(par_courriel(Some(mois), "interface", true, &en_liste(&partis, ", "), &reponse, detail, Some(versions))))?;
    let avertissements: Vec<String> = if noms_sans.is_empty() { Vec::new() } else { vec![sans_courriel_dit(&noms_sans)] };
    Ok(ContratsEnvoyes { partis, contrats, avertissements })
}

/// Ce que la demande de signature et son apercu disent des contrats coches dont le salarie n'a pas de courriel : ils ne
/// partent pas par courriel, ils s'impriment pour se signer en main propre, ou le courriel se saisit dans la fiche.
pub(crate) fn sans_courriel_dit(noms: &[String]) -> String {
    if noms.len() == 1 {
        format!(
            concat!("Pas de courriel dans la fiche de {} : son contrat ne part pas à la signature par courriel. Imprimez-le pour le faire signer en main propre, ou saisissez son courriel sur sa fiche (", droit::page!(Salaries), ")."),
            noms[0]
        )
    } else {
        format!(
            concat!("Pas de courriel dans les fiches de {} : leurs contrats ne partent pas à la signature par courriel. Imprimez-les pour les faire signer en main propre, ou saisissez leur courriel dans leur fiche (", droit::page!(Salaries), ")."),
            noms.join(", ")
        )
    }
}

/// Ce que l'envoi des avenants et l'apercu de la signature disent des avenants coches dont le salarie n'a pas de
/// courriel : ils ne partent pas par courriel, ils s'impriment pour se signer en main propre, ou le courriel se saisit.
pub(crate) fn avenants_sans_courriel_dit(noms: &[String]) -> String {
    if noms.len() == 1 {
        format!(
            concat!("Pas de courriel dans la fiche de {} : son avenant ne part pas à la signature par courriel. Imprimez-le pour le faire signer en main propre, ou saisissez son courriel sur sa fiche (", droit::page!(Salaries), ")."),
            noms[0]
        )
    } else {
        format!(
            concat!("Pas de courriel dans les fiches de {} : leurs avenants ne partent pas à la signature par courriel. Imprimez-les pour les faire signer en main propre, ou saisissez leur courriel dans leur fiche (", droit::page!(Salaries), ")."),
            noms.join(", ")
        )
    }
}

/// LA DEMANDE DE SIGNATURE : le mois, les contrats choisis, et l'etat de chaque contrat du mois tel que `signature-apercu` le lit au journal (demande, par
/// courriel ou non, revenu, caduc) : c'est lui qui dit, contrat par contrat, ce qui part en rappel.
pub(crate) struct DemandeDeSignature<'a> {
    pub mois: Mois,
    pub choisis: Choisis,
    pub etats_des_contrats: &'a [crate::contrats::ContratASigner],
    /// Les avenants qui partent apres ces contrats, dans le meme geste : l'envoi en fond les dit avec eux.
    pub avenants_ensuite: usize,
}

/// « 1 contrat et 2 avenants », ce qui part d'un geste de signature ; rien de ce qui n'y est pas.
pub(crate) fn contrats_et_avenants(contrats: usize, avenants: usize) -> String {
    [(contrats, "contrat", "contrats"), (avenants, "avenant", "avenants")].iter().filter(|(n, _, _)| *n > 0).map(|(n, un, des)| socle::ecran::compte(*n, un, des)).collect::<Vec<_>>().join(" et ")
}

impl DemandeDeSignature<'_> {
    /// L'etat du contrat n° `numero` de `salarie`, tel que `signature-apercu` le montre.
    fn etat(&self, salarie: &IdSalarie, numero: Option<&NumeroContrat>) -> Option<&crate::contrats::ContratASigner> {
        self.etats_des_contrats.iter().rev().find(|c| c.salarie == *salarie && c.numero.as_ref() == numero)
    }

    /// Le contrat se refait : parti, pas signe, et change depuis (`ContratASigner::caduc` sans `en_avenant`).
    fn refait(&self, salarie: &IdSalarie, numero: Option<&NumeroContrat>) -> bool {
        self.etat(salarie, numero).is_some_and(|c| c.caduc && !c.en_avenant)
    }

    /// UN RAPPEL : un courriel a deja demande de signer ce contrat (le journal le dit, `demande_par_courriel`). Un contrat
    /// refait qui annule et remplace est une autre piece : il n'est jamais un rappel.
    pub(crate) fn rappel(&self, salarie: &IdSalarie, numero: Option<&NumeroContrat>) -> bool {
        !self.refait(salarie, numero) && self.etat(salarie, numero).is_some_and(|c| c.demande_par_courriel)
    }

    /// LES CONTRATS QUE LA DEMANDE FAIT PARTIR : ceux qu'elle choisit (`contrats_choisis`), sans les contrats deja
    /// revenus signes, qui n'ont plus rien a signer (un changement s'y dit par un avenant). S'il ne reste rien, la
    /// demande le dit.
    fn contrats(&self, ctx: &Contexte, paies: &[Paie]) -> R<ParSalarie> {
        let signes = contrats_revenus_signes(ctx)?;
        let choisis = contrats_choisis(ctx, &self.choisis, self.mois, paies, &signes)?;
        if choisis.is_empty() {
            return Err(refus(aucun_contrat_a_envoyer(self.mois)));
        }
        Ok(choisis)
    }
}

/// « Aucun contrat a envoyer pour 2026-11. » : la demande ne fait rien partir.
fn aucun_contrat_a_envoyer(mois: Mois) -> String {
    format!("Aucun contrat à envoyer pour {}.", mois)
}

/// Ce que la demande dit d'elle-meme avant que rien ne parte : ce qu'elle dira (`avertissements`).
pub(crate) struct DemandeVerifiee {
    pub avertissements: Vec<String>,
}

/// CE QUE LA DEMANDE REFUSE D'ELLE-MEME, avant la boite et avant le mot de passe : la preuve ne se demande que pour ce
/// qui part. Un rappel renvoie le meme contrat, et seulement un contrat pas revenu, a jour. Rien n'est ecrit. Un contrat
/// parti imprime peut partir par courriel : l'envoi ne bloque pas, il se dit (`deja_parti_dit`), et ces phrases sont
/// rendues.
pub(crate) fn verifier_demande(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &DemandeDeSignature) -> R<DemandeVerifiee> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (_, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, d.mois, engagement::etats::DeQui::DeCeuxCi(&|s| d.choisis.regarde(s)), &departs)?;
    let (par_salarie, _) = avec_et_sans_courriel(d.contrats(ctx, &paies)?)?;
    let cles: Vec<(IdSalarie, Option<NumeroContrat>)> = par_salarie.iter().flat_map(|(k, ps, _)| ps.iter().map(|p| (k.clone(), p.engagement.numero.clone()))).collect();
    let mut verifiee = DemandeVerifiee { avertissements: Vec::new() };
    for (salarie, numero) in &cles {
        let numero = numero.as_ref();
        if d.rappel(salarie, numero) || d.refait(salarie, numero) {
            continue;
        }
        if let Some(dit) = deja_parti_dit(d.etats_des_contrats, salarie, numero) {
            verifiee.avertissements.push(dit);
        }
    }
    Ok(verifiee)
}

/// « Déjà parti, imprimé le 05/11/2026. » : ce que l'envoi par courriel d'un contrat deja parti dit, sans le refuser.
fn deja_parti_dit(etats: &[crate::contrats::ContratASigner], salarie: &IdSalarie, numero: Option<&NumeroContrat>) -> Option<String> {
    let c = etats.iter().rev().find(|c| c.salarie == *salarie && c.numero.as_ref() == numero)?;
    let quand = c.demande_le?.jour().jj_mm_aaaa();
    let comment = envois::etats::mot_de_la_remise(c.par, envois::etats::PlaceDeLaRemise::Phrase);
    Some(format!("Contrat n° {} de {} : déjà parti, {} le {}.", numero_dit(numero, "", "", SANS_NUMERO), c.nom, comment, quand))
}

/// LES CONTRATS QUI PARTENT PAR COURRIEL : ceux dont la fiche du salarie a un courriel ; les autres s'impriment (leurs
/// noms, pour le dire). Refus si aucun contrat choisi n'a de courriel : rien ne partirait.
type ParSalarie = Vec<(IdSalarie, Vec<Paie>, Vec<usize>)>;
fn avec_et_sans_courriel(choisis: ParSalarie) -> R<(ParSalarie, Vec<String>)> {
    let (avec, sans): (ParSalarie, ParSalarie) = choisis.into_iter().partition(|(_, ps, _)| ps[0].salarie.email.is_some());
    let noms: Vec<String> = sans.iter().map(|(k, ps, _)| crate::nom_a_l_ecran(&ps[0].salarie, k)).collect();
    if avec.is_empty() && !noms.is_empty() {
        return Err(refus(socle::mots!("{} Rien n'est parti.", sans_courriel_dit(&noms))));
    }
    Ok((avec, noms))
}

// ------------------------------------------------------------------ les avenants

// ------------------------------------------------------------------ le contrat signe ailleurs

/// LE DOSSIER DU CONTRAT SIGNE HORS DU LOGICIEL (`engagement::signe_ailleurs`) du salarie `cle` commence le `debut` : la
/// compagnie y depose, si elle le veut, le PDF de ce contrat ; il est garde avec elle (la sauvegarde l'emporte) et part
/// joint a chaque avenant envoye a la signature, pour que le salarie l'ait sous les yeux. Le logiciel ne le lit pas.
pub(crate) fn dossier_du_contrat_signe(racine: &std::path::Path, cle: &IdSalarie, debut: Jour) -> PathBuf {
    dossier_du_salarie(racine, cle).join(format!("contrat-du-{}", debut.iso()))
}

/// Le dossier du salarie `cle`, sous la compagnie : ce qu'elle y depose pour lui (ses contrats signes hors du logiciel).
pub(crate) fn dossier_du_salarie(racine: &std::path::Path, cle: &IdSalarie) -> PathBuf {
    racine.join("salaries").join(cle.as_str())
}

/// Les PDF deposes dans ce dossier, par ordre de nom.
pub(crate) fn contrat_signe_depose(racine: &std::path::Path, cle: &IdSalarie, debut: Jour) -> R<Vec<PathBuf>> {
    Ok(disque::fichiers::entrees(&dossier_du_contrat_signe(racine, cle, debut))?
        .into_iter()
        .flatten()
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        .collect())
}

/// Ce que l'ecran et la ligne de commande disent du dossier du contrat signe hors du logiciel : son chemin (la fenetre
/// l'ouvre, et le cree), les PDF deposes, et la phrase.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ContratSigneDit {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub chemin: std::path::PathBuf,
    pub deposes: Vec<String>,
    pub phrase: String,
}

/// Ce dossier, dit (`ContratSigneDit`).
pub(crate) fn contrat_signe_dit(ctx: &Contexte, cle: &IdSalarie, debut: Jour) -> R<ContratSigneDit> {
    let deposes: Vec<String> = contrat_signe_depose(&ctx.racine, cle, debut)?.iter().map(|p| NomDeFichier::du(p).map(String::from)).collect::<R<_>>()?;
    let qui = ctx.nomme(cle);
    let phrase = if deposes.is_empty() {
        format!("Le contrat de {} a été signé hors de PuppetPaie : son PDF, déposé dans son dossier, part joint à chaque avenant. Le dossier est vide.", qui)
    } else {
        format!("Le contrat signé de {} ({}) part joint à chaque avenant.", qui, deposes.join(", "))
    };
    Ok(ContratSigneDit { chemin: dossier_du_contrat_signe(&ctx.racine, cle, debut), deposes, phrase })
}

/// L'AVENANT A ENVOYER OU A IMPRIMER, verifie par la route : le contrat qu'il modifie (son salarie, son premier jour, le
/// mois ou il est parti, son numero et sa date), son numero d'avenant, son effet, ce qu'il change (`modifications`, que
/// `avenant-apercu` a montrees), le courriel du salarie ; un avenant parti et pas revenu (`repris`) repart tel quel.
#[derive(Debug, Clone)]
pub struct UnAvenant {
    pub salarie: IdSalarie,
    pub debut: Jour,
    pub mois: Mois,
    pub contrat: Option<NumeroContrat>,
    pub numero: engagement::numeros::NumeroDAvenant,
    /// Le jour du contrat qu'il modifie ; aucun pour un avenant repris (la piece est deja ecrite).
    pub date_contrat: Option<Jour>,
    pub effet: Jour,
    pub modifications: Vec<ArticleModifie>,
    /// Le courriel du salarie, s'il est dit : sans lui, l'avenant ne part pas par courriel.
    pub destinataire: Option<droit::fiche::Courriel>,
    /// L'avenant deja parti et pas revenu, qui repart tel quel (`Repris`) ; aucun : un avenant neuf, ecrit ici.
    pub repris: Option<Repris>,
    /// L'avenant neuf refait celui parti sous le meme numero, pas signe, le jour dit : un seul papier attend sa
    /// signature, le message dit lequel signer. Vrai : il etait parti par courriel (sinon remis en main propre).
    pub remplace: Option<(Jour, bool)>,
}

/// L'AVENANT DEJA PARTI ET PAS REVENU, qui repart tel quel : sa piece, dans `sorties/<mois>/envoi/`, et comment il est
/// deja parti, que le journal dit.
#[derive(Debug, Clone)]
pub struct Repris {
    pub fichier: NomDeFichier,
    pub deja: DejaParti,
}

/// Comment un avenant repris est deja parti : un courriel l'a deja demande (le redemander est un rappel), ou il n'est
/// parti qu'imprime, le jour dit (il part par courriel pour la premiere fois, sans « Rappel », et le dit).
#[derive(Debug, Clone)]
pub enum DejaParti {
    ParCourriel,
    Imprime { le: socle::paris::InstantOuJour },
}

impl UnAvenant {
    /// Un rappel : un courriel a deja demande de signer cette piece.
    pub fn rappel(&self) -> bool {
        matches!(self.repris, Some(Repris { deja: DejaParti::ParCourriel, .. }))
    }

    /// « Avenant n° 1 de Nom : déjà parti, imprimé le 05/11/2026. », quand il n'est parti qu'imprimé.
    pub(crate) fn deja_parti(&self, nom: &str) -> Option<String> {
        let Some(Repris { deja: DejaParti::Imprime { le }, .. }) = &self.repris else { return None };
        Some(format!("Avenant n° {} de {} : déjà parti, imprimé le {}.", self.numero, nom, le.jour().jj_mm_aaaa()))
    }

    /// Le numero du contrat qu'il modifie, ou « (sans numéro) ».
    fn contrat(&self) -> String {
        numero_dit(self.contrat.as_ref(), "", "", SANS_NUMERO)
    }

    /// CE QU'IL CHANGE, dans la phrase du courriel : « qui modifie l'article 4 « Rémunération » », puis ce qui se dit
    /// en clair, « qui dit : à compter du 01/03/2027, … ».
    fn ce_qui_change(&self) -> String {
        let (dits, cites): (Vec<&ArticleModifie>, Vec<&ArticleModifie>) = self.modifications.iter().partition(|m| m.en_clair());
        let articles: Vec<String> =
            cites.iter().map(|m| format!("l'article {}« {} »", m.numero.iter().map(|x| format!("{} ", x)).collect::<String>(), m.article)).collect();
        // Chaque phrase, sans son point, sa premiere lettre en minuscule : elles se suivent dans une seule.
        let phrases: Vec<String> = dits
            .iter()
            .filter_map(|m| m.phrase.as_deref())
            .map(|p| p.trim_end_matches('.'))
            .map(|p| p.chars().take(1).flat_map(char::to_lowercase).chain(p.chars().skip(1)).collect())
            .collect();
        let modifie = (!articles.is_empty()).then(|| format!("qui modifie {}", et_fr(&articles)));
        let dit = (!phrases.is_empty()).then(|| format!("qui dit : {}", phrases.join(" ; ")));
        modifie.into_iter().chain(dit).collect::<Vec<_>>().join(" et ")
    }
}

/// Les modifications telles que la fabrique de l'avenant les met en page (`documents::contrat::ecrire_avenant`).
pub(crate) fn pour_la_piece(modifications: &[ArticleModifie]) -> Vec<fabrique_pdf::forme::Modification> {
    modifications
        .iter()
        .map(|m| fabrique_pdf::forme::Modification {
            numero: m.numero,
            article: m.article.clone(),
            avant: m.avant.clone(),
            apres: m.apres.clone(),
            phrase: m.phrase.clone(),
        })
        .collect()
}

/// Ce qui se dit du contrat d'une paie dans un courriel et dans l'apercu de son avenant : son nom (`contrat_ecrit.nom`
/// de sa nature), « pour » son spectacle s'il en a un, sa periode.
pub(crate) struct ContratNomme {
    pub(crate) spectacle: String,
    pub(crate) nom_du_contrat: String,
    pub(crate) pour: String,
    pub(crate) periode: String,
}

impl ContratNomme {
    pub(crate) fn de(p: &Paie) -> R<ContratNomme> {
        let spectacle = p.titre()?;
        Ok(ContratNomme {
            nom_du_contrat: p.engagement.nat()?.nom_du_contrat(),
            pour: if p.spectacle.is_some() { format!(" pour {}", spectacle) } else { String::new() },
            periode: periode_de(p),
            spectacle,
        })
    }
}

/// L'AVENANT `a` DU CONTRAT DE `salarie`, ECRIT : son PDF dans `sorties/<mois>/envoi/` (la piece partie, a cote de celle
/// du contrat), et ce que le journal en dira. Un avenant repris repart sur son PDF parti, sans le reecrire. Rend le PDF, l'entree
/// du journal et la paie du contrat.
fn avenant_ecrit(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    salarie: &IdSalarie,
    a: &UnAvenant,
    saisies: &mut HashMap<(Mois, IdSalarie), Vec<Paie>>,
    departs: &engagement::departs::Departs,
) -> R<(PathBuf, ContratParti, Paie)> {
    let mois_a = a.mois;
    let (p, ailleurs) = paie_de_l_avenant(ctx, compagnie, salarie, a, saisies, departs)?;
    let p = &p;
    let ent = documents::avenant::ent_du_mois(ctx, mois_a);
    // Il se lit et s'ecrit dans les sorties de son mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une
    // annee close).
    let (sorties, avenant) = (documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois_a)?, documents::PieceDuMois::Avenant);
    let pdf = match &a.repris {
        Some(r) => avenant_repris(&sorties, salarie, a, r)?,
        None => sorties.ecrire(|s| {
            // L'avenant qui en refait un autre porte son propre nom : le PDF parti avant lui reste sur le disque.
            let f = avenant.dossier().sous(s).join(nom_de_l_avenant(salarie, a, if a.remplace.is_some() { "_remplace" } else { "" }));
            ecrire_l_avenant(ctx, salarie, a, p, ailleurs, &f)?;
            Ok(f)
        })?,
    };
    let c = ContratParti {
        salarie: salarie.clone(),
        contrat: p.engagement.contrat(),
        numero: a.contrat.clone(),
        fichier: NomDeFichier::du(&pdf)?,
        spectacle: Some(p.titre()?),
        mois: a.mois,
        acte: Some(ActeDuContrat::Avenant),
        avenant: Some(a.numero),
        remplace: None,
        effet: Some(a.effet),
        modifie: Some(a.modifications.iter().map(|m| m.article.clone()).collect()),
        modifications: Some(a.modifications.clone()),
        clauses: Some(clauses_du_contrat(ctx, p, &ent)?),
        code: None,
        adresse: None,
        relance: None,
        // Le PDF tel qu'il part (un avenant repris repart sur celui qui est parti) : son exemplaire contresigne commencera par ces
        // octets-la.
        empreinte: Some(envois::journal::empreinte_fichier(&pdf).map_err(|m| m.reclasser(Classe::Disque))?),
        message: None,
        // Un avenant au contrat signe hors du logiciel : la piece se refait de meme (`depart::refaire_le_contrat`), et le
        // PDF du contrat signe, depose dans son dossier, part avec lui.
        ailleurs,
        modele: None,
        // Repris, il repart tel quel : la ligne qui l'a ecrit dit ses pages.
        pages: a.repris.is_none().then(|| documents::contrat::pages_du_contrat(&ent)),
    };
    Ok((pdf, c, p.clone()))
}

/// LA PAIE DU CONTRAT QU'UN AVENANT MODIFIE, et s'il est signe hors du logiciel. Un avenant designe son contrat par son
/// numero : sans numero, il n'en designe aucun. Son engagement se retrouve par ce numero, ou qu'il soit ecrit ; sa paie
/// presente se lit au mois de ses dates (`mois_de_sa_paie`).
fn paie_de_l_avenant(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    salarie: &IdSalarie,
    a: &UnAvenant,
    saisies: &mut HashMap<(Mois, IdSalarie), Vec<Paie>>,
    departs: &engagement::departs::Departs,
) -> R<(Paie, bool)> {
    let aucun = || refus(socle::mots!("Aucun contrat de {} commençant le {} dans les engagements de {}.", salarie, a.debut.jj_mm_aaaa(), a.mois));
    let numero = a.contrat.as_ref().ok_or_else(aucun)?;
    let mois_paie = engagement::etats::valide_du_contrat(ctx, salarie, numero)?.ok_or_else(aucun)?.mois_de_sa_paie(a.mois, &ctx.lu.catalogues)?;
    let sien = (mois_paie, salarie.clone());
    if !saisies.contains_key(&sien) {
        let (_, p) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois_paie, engagement::etats::DeQui::DeCeuxCi(&|s| s == salarie), departs)?;
        saisies.insert(sien.clone(), p);
    }
    let paies = &saisies[&sien];
    let rang_p = envois::etats::paie_du_contrat(paies, salarie, numero)?.ok_or_else(aucun)?;
    let p = paies[rang_p].clone();
    let ailleurs = engagement::signe_ailleurs(&ctx.lu, &p.engagement)?;
    Ok((p, ailleurs))
}

/// Le PDF d'un avenant repris, tel qu'il est parti, dans les envois de son mois.
fn avenant_repris(sorties: &documents::sorties_du_mois::SortiesDuMois, salarie: &IdSalarie, a: &UnAvenant, r: &Repris) -> R<PathBuf> {
    let avenant = documents::PieceDuMois::Avenant;
    sorties.fichier(avenant.dossier(), &r.fichier)?.ok_or_else(|| {
        socle::echec::refus_avec(
            socle::mots!("L'avenant n° {} de {} n'est plus dans les envois de son mois : il ne repart pas tel quel. Rien n'est parti.", a.numero, salarie),
            socle::echec::Lieu { chemin: Some(avenant.dossier().chemin(a.mois).to_string()), fichier: Some(r.fichier.clone().into()), ..Default::default() },
        )
        .reclasser(Classe::Refuse)
    })
}

/// Le nom du PDF d'un avenant neuf.
fn nom_de_l_avenant(salarie: &IdSalarie, a: &UnAvenant, suffixe: &str) -> String {
    format!(
        "{}{}_{}_{}_{}{}.pdf",
        documents::SorteDePieceProduite::Avenant.prefixe(),
        a.numero,
        salarie,
        numero_de_fichier(a.contrat.as_ref()),
        a.mois.etiquette(),
        suffixe
    )
}

/// L'AVENANT NEUF, ECRIT dans `f` : le seul endroit qui le fabrique, pour le depart comme pour le regarder avant
/// (`avenant_a_part`). Le modele du contrat qu'il modifie, dont il suit l'avenant : celui avec lequel ce contrat est
/// parti ; signe hors du logiciel, celui que son engagement suit.
fn ecrire_l_avenant(ctx: &Contexte, salarie: &IdSalarie, a: &UnAvenant, p: &Paie, ailleurs: bool, f: &std::path::Path) -> R<()> {
    let ent = documents::avenant::ent_du_mois(ctx, a.mois);
    let modele = if ailleurs {
        crate::modeles_contrat::du_contrat(ctx, p)?
    } else {
        let j = envois::journal::lu(&ctx.racine)?;
        let parti = envois::etats::contrat_parti(&j.lignes, &j.departs, salarie, a.contrat.as_ref());
        crate::modeles_contrat::du_contrat_parti(ctx, parti.as_ref().and_then(|x| x.modele.as_ref()), p)?
    };
    let date_contrat = a.date_contrat.ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un avenant neuf ne dit pas la date du contrat qu'il modifie.")))?;
    documents::contrat::ecrire_avenant(ctx, p, &ent, f, &pour_la_piece(&a.modifications), a.numero, date_contrat, a.effet, ctx.aujourdhui, &modele, ailleurs, a.remplace.map(|(le, _)| le), documents::contrat::Pages::du_jour(&ent))
}

// ------------------------------------------------------------------ le papier qui partirait

/// Le dossier ou se fait le papier qu'on regarde avant l'envoi : celui des apercus, hors des sorties.
pub(crate) fn dossier_des_apercus(ctx: &Contexte) -> R<PathBuf> {
    let d = documents::DossierDeTravail::Apercus.sous(&ctx.racine);
    std::fs::create_dir_all(&d).map_err(|e| erreur(Classe::Disque, socle::mots!("{} : {}", d.display(), e)))?;
    Ok(d)
}

/// LE CONTRAT QUI PARTIRAIT, fait a part pour se regarder avant l'envoi (`papier-apercu`) : les contrats `cible` du
/// mois, par la fabrication du depart (`documents::contrat::description`, le modele que suit l'engagement, le contrat
/// qu'il remplace), dans le dossier des apercus ; rien dans les sorties, rien au journal. Le refus d'un contrat qui ne
/// part pas est celui du depart (`contrats_choisis`).
pub(crate) fn contrat_a_part(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, cible: Cible) -> R<PathBuf> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let choisis = Choisis { salaries: None, contrats: Some(vec![cible]), ecartes: Vec::new() };
    let (data, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, mois, engagement::etats::DeQui::DeCeuxCi(&|s| choisis.regarde(s)), &departs)?;
    let signes = contrats_revenus_signes(ctx)?;
    let par_salarie = contrats_choisis(ctx, &choisis, mois, &paies, &signes)?;
    let (remplacements, _) = remplacements_de(ctx, compagnie, mois, &par_salarie)?;
    let ent = documents::avenant::ent_du_mois(ctx, data.mois);
    let d = dossier_des_apercus(ctx)?;
    let mut pdf = None;
    for (cle, ps, _) in &par_salarie {
        let modeles = ps.iter().map(|p| crate::modeles_contrat::du_contrat(ctx, p)).collect::<R<Vec<_>>>()?;
        let f = d.join(nom_du_pdf(cle, ps, &data.mois.etiquette(), "")?);
        documents::fabrique::ecrire_pdf(&documents::contrat::description(ctx, ps, &modeles, &ent, &remplacements, &[], documents::contrat::Pages::du_jour(&ent))?, &f)?;
        pdf = Some(f);
    }
    pdf.ok_or_else(|| refus(socle::mots!("Aucun contrat à faire signer pour {}.", mois)))
}

/// L'AVENANT QUI PARTIRAIT, fait a part pour se regarder avant l'envoi (`papier-apercu`) : un avenant neuf par sa
/// fabrication (`ecrire_l_avenant`), dans le dossier des apercus ; un avenant repris, le PDF parti qui repart.
pub(crate) fn avenant_a_part(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, a: &UnAvenant) -> R<PathBuf> {
    if let Some(r) = &a.repris {
        return avenant_repris(&documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, a.mois)?, salarie, a, r);
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (p, ailleurs) = paie_de_l_avenant(ctx, compagnie, salarie, a, &mut HashMap::new(), &departs)?;
    let f = dossier_des_apercus(ctx)?.join(nom_de_l_avenant(salarie, a, ""));
    ecrire_l_avenant(ctx, salarie, a, &p, ailleurs, &f)?;
    Ok(f)
}

/// Ce que `envoyer_avenants` rend : les adresses servies, et les avenants partis.
pub(crate) struct Avenants {
    pub partis: Vec<droit::fiche::Courriel>,
    pub avenants: Vec<ContratParti>,
}

/// Ecrit les avenants et les envoie a la signature, avec le bouton « Je signe » -- le meme circuit que le contrat. UN
/// COURRIEL PAR SALARIE : ses avenants en pieces jointes -- un PDF chacun, qui garde son numero -- et un seul code, dont la
/// reponse vaut pour tous. `par_salarie` : les avenants deja verifies par la route (chacun a un objet, une date d'effet
/// lisible, un destinataire).
///
/// Le journal `contrat-signature` porte une ligne par courriel, `acte: "avenant"` et le numero de chacun ;
/// la version de chaque engagement y est notee, et c'est elle qui dit ensuite que le contrat est a jour.
pub(crate) fn envoyer_avenants(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, par_salarie: &[(IdSalarie, Vec<UnAvenant>)], client: &mut dyn Courriel) -> R<Avenants> {
    let (signataire, raison) = signataire_et_raison(ctx)?;
    let expediteur = droit::fiche::Courriel::lire(&client.compte().to_lowercase())?;
    // La saisie de chaque mois, lue une fois : rien ne l'ecrit pendant l'envoi.
    let mut saisies: HashMap<(Mois, IdSalarie), Vec<Paie>> = HashMap::new();
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (mut partis, mut faits): (Vec<droit::fiche::Courriel>, Vec<ContratParti>) = (Vec::new(), Vec::new());
    for (salarie, aa) in par_salarie {
        let mois = aa[0].mois;
        let (an, nom_mois) = (mois.annee(), mois.nom(socle::mois::Graphie::Accentuee));
        let mut pdfs: Vec<PathBuf> = Vec::new();
        let mut lignes_contrats: Vec<ContratParti> = Vec::new();
        let mut nommes: Vec<ContratNomme> = Vec::new();
        let mut sal: Option<droit::fiche::SalarieDuContrat> = None;
        for a in aa {
            let (pdf, mut c, p) = avenant_ecrit(ctx, compagnie, salarie, a, &mut saisies, &departs)?;
            nommes.push(ContratNomme::de(&p)?);
            sal = Some(p.salarie.clone());
            c.adresse = a.destinataire.as_ref().map(|d| droit::fiche::Courriel::lire(&d.trim().to_lowercase())).transpose()?;
            c.relance = Some(a.rappel());
            lignes_contrats.push(c);
            pdfs.push(pdf);
        }
        let Some(sal) = sal else { continue };
        let Some(adresse) = lignes_contrats[0].adresse.clone() else {
            return Err(refus(socle::mots!("L'avenant de {} n'a pas de destinataire : son courriel manque. Rien n'est parti.", salarie)));
        };
        let code = code_au_hasard(SorteDeDemande::Signature).map_err(|m| m.reclasser(Classe::Disque))?;
        let mut spectacles: Vec<String> = Vec::new();
        for n in &nommes {
            if !spectacles.contains(&n.spectacle) {
                spectacles.push(n.spectacle.clone());
            }
        }
        // LE CONTRAT SIGNE HORS DU LOGICIEL : ses avenants le nomment par son premier jour (le numero que le logiciel lui
        // a donne n'est pas sur le papier) et disent en clair ce qui change ; le PDF depose dans son dossier part avec eux.
        let mut joints: Vec<PathBuf> = Vec::new();
        for (a, c) in aa.iter().zip(&lignes_contrats) {
            if c.ailleurs {
                joints.extend(contrat_signe_depose(&ctx.racine, salarie, a.debut)?);
            }
        }
        // Chaque avenant, son contrat nomme, et si ce contrat a ete signe hors du logiciel.
        let chacun: Vec<(&UnAvenant, &ContratNomme, bool)> = aa.iter().zip(&nommes).zip(&lignes_contrats).map(|((a, n), c)| (a, n, c.ailleurs)).collect();
        let contrat_dit = |(a, n, ailleurs): (&UnAvenant, &ContratNomme, bool)| -> String {
            if ailleurs { format!("{} commencé le {}", n.nom_du_contrat, a.debut.jj_mm_aaaa()) } else { format!("{} n° {}", n.nom_du_contrat, a.contrat()) }
        };
        let un = |(a, n, ailleurs): (&UnAvenant, &ContratNomme, bool)| -> String {
            // Le contrat signe ailleurs se nomme deja par son premier jour : sa periode ne se redit pas.
            let periode = if ailleurs { String::new() } else { format!(", {}", n.periode) };
            format!("l'avenant n° {} à ton {}{}{}, {}", a.numero, contrat_dit((a, n, ailleurs)), n.pour, periode, a.ce_qui_change())
        };
        let sujet_de = |spectacle: &str| envoi::formater(SUJET_SIGNATURE, &[("spectacle", spectacle.to_string()), ("mois", nom_mois.to_string()), ("annee", an.to_string())]);
        let (mut sujet, mut liste, quoi);
        if aa.len() == 1 {
            let (a, n, _) = chacun[0];
            sujet = if n.pour.is_empty() {
                format!("Avenant n° {} - {} - {} {}", a.numero, capitaliser(&n.nom_du_contrat), nom_mois, an)
            } else {
                format!("Avenant n° {} - {}", a.numero, sujet_de(&n.spectacle))
            };
            liste = format!("Tu trouveras ci-joint {} ; le reste du contrat ne change pas.", un(chacun[0]));
            quoi = format!("l'avenant n° {} au {}{}", a.numero, contrat_dit(chacun[0]), n.pour);
        } else {
            sujet = format!(
                "Avenants - {}",
                if spectacles.len() == 1 {
                    sujet_de(&spectacles[0])
                } else {
                    envoi::formater(SUJET_SIGNATURE_PLURIEL, &[("mois", nom_mois.to_string()), ("annee", an.to_string())])
                }
            );
            let morceaux: Vec<String> = chacun.iter().map(|x| format!("  - {} ;", un(*x))).collect();
            liste = format!("Tu trouveras ci-joint {} avenants à tes contrats, un document chacun :\n{}\nLe reste de chaque contrat ne change pas.", aa.len(), morceaux.join("\n"));
            quoi = format!(
                "les avenants suivants : {}",
                chacun.iter().map(|x| format!("n° {} au {}{}", x.0.numero, contrat_dit(*x), x.1.pour)).collect::<Vec<_>>().join(" ; ")
            );
        }
        let pieces: Vec<(String, bool)> = aa.iter().map(|a| (format!("l'avenant n° {}", a.numero), a.rappel())).collect();
        (sujet, liste) = rappel_du_courriel(sujet, liste, &pieces, if aa.len() == 1 { RAPPEL_RELANCE_AVENANT } else { RAPPEL_RELANCE_AVENANTS });
        // UN SEUL PAPIER ATTEND : l'avenant refait dit lequel signer.
        for a in aa {
            if let Some((le, par_courriel)) = a.remplace {
                let ce = if aa.len() == 1 { "Cet avenant".to_string() } else { format!("L'avenant n° {}", a.numero) };
                let parti = if par_courriel { "envoyé" } else { "remis" };
                liste.push_str(&format!("\n\n{} remplace celui {} le {} : c'est celui-ci qu'il faut signer.", ce, parti, le.jj_mm()));
            }
        }
        if !joints.is_empty() {
            liste = format!("{}\nTon contrat signé est joint aussi, pour que tu l'aies sous les yeux.", liste);
        }
        let message = message_de_signature(
            &Demande {
                cle: salarie,
                sal: &sal,
                adresse: &adresse,
                sujet: &sujet,
                liste: &liste,
                quoi: &quoi,
                le_signer: if aa.len() == 1 { "le signer" } else { "les signer" },
                exemplaire: if aa.len() == 1 { "ton avenant" } else { "tes avenants" },
                avant_travail: "",
                code: &code,
                expediteur: &expediteur,
                signataire: &signataire,
                raison: &raison,
            },
            pdfs.iter().chain(&joints).cloned().collect(),
        )?;
        for c in lignes_contrats.iter_mut() {
            c.code = Some(code.clone());
        }
        let versions = envois::journal::versions_des_contrats(ctx, &lignes_contrats)?;
        let le_mois = Some(mois);
        let mut identifiants: Vec<envoi::IdDeCourriel> = Vec::new();
        crate::envois_en_fond::partir(ctx, || {
            let n = par_salarie.iter().map(|(_, aa)| aa.len()).sum();
            // Tous les avenants de ce mois partent par cette route, chaque salarie son courriel.
            let part = crate::envois_en_fond::CeQuiPartDeLEtape::Contrats(
                par_salarie.iter().flat_map(|(s, aa)| aa.iter().filter(|a| a.mois == mois).map(move |a| (s.clone(), a.contrat.clone()))).collect(),
            );
            Ok(crate::envois_en_fond::EnvoiQuiPart {
                quoi: contrats_et_avenants(0, n),
                place: crate::envois_en_fond::PlaceDeLEnvoi::Etape { mois, etape: crate::etapes::QuelleEtape::Signature, part },
                refaire: Some(crate::etapes::refaire_la_signature(mois)),
                avertissements: Vec::new(),
            })
        })?;
        let partis_ici = match envoi::envoyer_suivi(std::slice::from_ref(&message), &expediteur, client, Some(&mut identifiants), None) {
            Ok(p) => p,
            Err(e) => {
                let servis = versions_des_servis(&versions, std::slice::from_ref(&message), e.partis.len());
                let detail = DetailSignature { contrats: lignes_contrats.clone(), remise: ModeDeRemise::Courriel, expediteur: None, relance: None, acte: None, partis: None, echec_a: None };
                noter_echec_d_envoi(ctx, Ligne::ContratSignature, le_mois, "interface", &e.partis, &e.echoue, &e.echec.phrase, detail, Some(servis))?;
                return Err(e.echec);
            }
        };
        for c in lignes_contrats.iter_mut() {
            c.message = identifiants.first().cloned();
        }
        let reponse = format!(
            "{} envoyé(s) à la signature",
            aa.iter().map(|a| format!("avenant n° {} au contrat {}{}", a.numero, numero_dit(a.contrat.as_ref(), "", "", SANS_NUMERO), if a.rappel() { " (relance)" } else { "" })).collect::<Vec<_>>().join("; ")
        );
        let detail = DetailSignature {
            contrats: lignes_contrats.clone(),
            remise: ModeDeRemise::Courriel,
            expediteur: Some(expediteur.clone()),
            relance: Some(aa.iter().all(UnAvenant::rappel)),
            acte: Some(ActeDuContrat::Avenant),
            partis: None,
            echec_a: None,
        };
        noter(ctx, Ligne::ContratSignature(par_courriel(le_mois, "interface", true, &en_liste(&partis_ici, ", "), &reponse, detail, Some(versions))))?;
        partis.extend(partis_ici);
        faits.extend(lignes_contrats);
    }
    Ok(Avenants { partis, avenants: faits })
}
