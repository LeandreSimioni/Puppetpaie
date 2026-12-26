//! L'ETAT DE LA DSN D'UN MOIS, composé ici et nulle part ailleurs (l'accueil, le mois tenu avant, les rappels, la
//! clôture, l'échéancier, le panneau, le suivi d'un dépôt et le dépôt réel le lisent) : le journal des dépôts d'abord
//! (un dépôt que les retours attestent y entre de lui-même : `reprise_journal::reprendre_les_depots`) ; à défaut, la DSN
//! que l'import a lue pour ce mois (le fichier de l'ancien logiciel) -- le mois est déclaré, rien ne propose de la
//! refaire (règle 4 : une déclaration déposée ne se régénère pas, et PuppetPaie n'a pas calculé ce mois). Un mois tenu
//! avant sans aucune trace le dit, sans le dire « en retard » ni proposer de la produire.
//!
//! Ce que l'état veut dire (partie, déposée, à faire) se lit ici, par les méthodes d'[`EtatDsn`] ; sa forme est
//! déclarée une fois (`EtatDsn`, `Etat`), et c'est elle que les routes rendent.

use droit::fiche::{Lue as _, Nic};
use serde::Serialize;

use droit::contexte::Contexte;
use envois::etats;
use socle::echec::R;
use socle::mois::Mois;

/// Où en est la DSN d'un mois : « passee », « attente », « refusee » (le journal) ; « importee » (la DSN de l'ancien
/// logiciel) ; « sans_trace » (un mois tenu avant dont rien ne garde la DSN, qui ne se réclame pas) ; « a_deposer » (un
/// mois de ce logiciel dont la DSN n'est pas partie).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    Passee,
    Attente,
    Refusee,
    Importee,
    SansTrace,
    ADeposer,
}

/// L'état de la DSN d'un mois : `etat`, ce que l'écran en dit (`courte`, `phrase` ; aucun mot pour une DSN à déposer),
/// le jour du dépôt (`quand`, au journal), et pour une DSN du journal les `anomalies` du bilan et si France Travail a
/// renvoyé l'attestation employeur qu'il en édite (`aer_recue`).
/// Il se relit avec la reponse qui le porte (le refus d'une seconde DSN du mois, `routes::enveloppe::APart`).
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtatDsn {
    pub etat: Etat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub courte: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phrase: Option<String>,
    pub quand: Option<socle::paris::InstantOuJour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anomalies: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aer_recue: Option<bool>,
}

impl EtatDsn {
    fn est(&self, etats: &[Etat]) -> bool {
        etats.contains(&self.etat)
    }

    /// Une DSN est partie pour ce mois et n'est pas refusée : passée, retour attendu, ou déposée par l'ancien logiciel.
    pub fn partie(&self) -> bool {
        self.est(&[Etat::Passee, Etat::Attente, Etat::Importee])
    }

    /// Une DSN de ce logiciel est sur la plate-forme, refusée comprise.
    pub fn deposee(&self) -> bool {
        self.est(&[Etat::Passee, Etat::Attente, Etat::Refusee])
    }

    /// France Travail n'a pas encore renvoyé l'attestation employeur (AER) qu'elle édite de cette DSN, déposée ou non.
    pub fn aer_attendue(&self) -> bool {
        self.est(&[Etat::ADeposer, Etat::Attente, Etat::Refusee, Etat::Passee]) && self.aer_recue != Some(true)
    }

    /// Le bilan l'a refusée.
    pub fn refusee(&self) -> bool {
        self.etat == Etat::Refusee
    }

    /// La DSN reste à faire : refusée, ou jamais partie d'un mois de ce logiciel.
    pub fn a_faire(&self) -> bool {
        self.est(&[Etat::Refusee, Etat::ADeposer])
    }

    /// Ce que l'état dit d'un mot à l'écran et en entier, sans jour de dépôt.
    fn dit(etat: Etat, courte: &str, phrase: &str) -> EtatDsn {
        EtatDsn { etat, courte: Some(courte.to_string()), phrase: Some(phrase.to_string()), quand: None, anomalies: None, aer_recue: None }
    }
}

/// L'état de la DSN de `mois` ; `nic` : l'établissement (`None` : le principal ; les états du journal sont les siens).
pub fn du_mois(ctx: &Contexte, le_mois: Mois, nic: Option<&Nic>) -> R<EtatDsn> {
    let lignes = envois::journal::lu(&ctx.racine).map(|j| j.lignes)?;
    du_mois_dans(ctx, &lignes, le_mois, nic)
}

/// `du_mois`, dans les lignes du journal deja lu par le geste (`envois::journal::lu`) : ce qui lit l'etat de plusieurs
/// mois ne relit pas le journal pour chacun.
fn du_mois_dans(ctx: &Contexte, lignes: &[envois::journal::Ligne], le_mois: Mois, nic: Option<&Nic>) -> R<EtatDsn> {
    let mois = le_mois;
    let principal = ctx.entreprise.nic_principal();
    // UNE DSN PARTIE QUI NOMME SON ETABLISSEMENT ne se range sous le siege que par le NIC de la fiche Employeur. Vide, la
    // fiche n'a que le siege (`etats::de_l_etablissement`) ; illisible, il attend d'etre saisi de nouveau, et l'etat de ce
    // mois ne se dit pas d'ici la : pris pour vide, il dirait « a deposer » une DSN partie.
    let nommee = || envois::journal::filtrer(&lignes, Some(documents::Acte::Dsn), Some(le_mois), None).any(|l| l.etablissement().is_some());
    let nic_attend = || droit::fiche::cases_illisibles(ctx.entreprise_brute()).contains(&droit::fiche::CaseEntreprise::Nic.into());
    if nic.is_none() && principal.is_none() && nommee() && nic_attend() {
        return Err(socle::echec::erreur(
            socle::echec::Classe::ValeurARedire,
            socle::mots!("L'état de la DSN {} attend le NIC de la fiche Employeur, à saisir de nouveau.", socle::texte::de(&le_mois.libelle(socle::mois::Graphie::Accentuee))),
        ));
    }
    if let Some(e) = etats::etat_dsn_du_mois(&lignes, le_mois, nic, principal) {
        let quand = e.quand.dit();
        let (etat, courte, phrase) = if e.refusee {
            (Etat::Refusee, "refusée".to_string(), format!("DSN déposée le {} — REFUSÉE par la plate-forme", quand))
        } else if e.passee {
            (Etat::Passee, "déposée — passée".to_string(), format!("DSN déposée le {} — passée", quand))
        } else {
            (Etat::Attente, "déposée — retour attendu".to_string(), format!("DSN déposée le {} — retour attendu", quand))
        };
        return Ok(EtatDsn { etat, courte: Some(courte), phrase: Some(phrase), quand: Some(e.quand), anomalies: Some(e.anomalies), aer_recue: Some(e.aer_recue) });
    }
    if let Some(etablie) = dsn_importee_le(&ctx.lu, mois)? {
        const SANS_BILAN: &str = "aucun bilan de la plate-forme n'est lu pour elle. Rien n'est à refaire ici.";
        let phrase = match etablie {
            Some(j) => format!("DSN déclarée avant PuppetPaie : celle de l'ancien logiciel, importée (établie le {}) — {}", j.jj_mm_aaaa(), SANS_BILAN),
            None => format!("DSN déclarée avant PuppetPaie : celle de l'ancien logiciel, importée — {}", SANS_BILAN),
        };
        return Ok(EtatDsn::dit(Etat::Importee, "déclarée avant PuppetPaie", &phrase));
    }
    if !importe(&ctx.lu, mois)? {
        return Ok(EtatDsn { etat: Etat::ADeposer, courte: None, phrase: None, quand: None, anomalies: None, aer_recue: None });
    }
    Ok(EtatDsn::dit(
        Etat::SansTrace,
        "aucune trace de sa DSN",
        "Mois tenu avant PuppetPaie : aucune trace de sa DSN — ni au journal, ni dans les retours relevés, ni parmi les DSN importées. Si elle est partie, le relevé des retours ou l'import de la DSN de l'ancien logiciel la retrouvera ; si elle n'est jamais partie, elle se fait dans le logiciel qui a calculé ces paies.",
    ))
}

/// Le mois est-il tenu avant ce logiciel : aucun engagement de la saisie ne le touche, et un engagement importe le touche.
pub fn importe(lu: &droit::contexte::LuDeLaCompagnie, mois: Mois) -> R<bool> {
    if engagement::stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.a_une_saisie(mois)? {
        return Ok(false);
    }
    Ok(!engagement::importe::du_mois(lu, mois)?.is_empty())
}

/// LA DSN QUE L'IMPORT A LUE POUR `mois` (`engagement::importe::dsn_deposee`), que la saisie touche aussi le mois ou
/// non : `Some` du jour que le fichier de l'ancien logiciel porte (S20.G00.05.007, sa constitution ; aucun s'il n'en
/// porte pas), pas celui d'un depot -- aucun bilan de la plate-forme n'est lu pour lui. `None` : aucune DSN.
pub(crate) fn dsn_importee_le(lu: &droit::contexte::LuDeLaCompagnie, mois: Mois) -> R<Option<Option<socle::date::Jour>>> {
    Ok(engagement::importe::dsn_deposee(lu, mois)?.map(|x| x.paie.depose_le))
}

/// LA DSN QUI PORTE LES CORRECTIONS DE `mois` : la premiere DSN d'un mois suivant qui n'est pas partie (ni ici, ni par
/// l'ancien logiciel, `engagement::importe::dsn_deposee`) et qui peut encore partir (`trop_tard`). Une correction se declare dans la DSN suivante (cahier
/// technique DSN 2026.1, § 2.1.2.1, `atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt`).
pub fn dsn_qui_porte(ctx: &Contexte, mois: Mois) -> R<Mois> {
    let lignes = envois::journal::lu(&ctx.racine).map(|j| j.lignes)?;
    dsn_qui_porte_dans(ctx, &lignes, mois)
}

/// LA DSN DE `mois` NE SE DEPOSE PLUS : son dernier jour de depot est passe (`Echeance::fenetre`).
pub fn trop_tard(ctx: &Contexte, mois: Mois) -> R<bool> {
    Ok(declarations::echeance_dsn::de_la_compagnie(ctx, mois)?.fenetre(&ctx.aujourdhui)? == declarations::echeance_dsn::FenetreDeDepot::Fermee)
}

/// `dsn_qui_porte`, dans les lignes du journal deja lu par le geste.
fn dsn_qui_porte_dans(ctx: &Contexte, lignes: &[envois::journal::Ligne], mois: Mois) -> R<Mois> {
    let mut porteur = mois.suivant();
    while !peut_porter(ctx, lignes, porteur)? {
        porteur = porteur.suivant();
    }
    Ok(porteur)
}

/// LA DSN DE `mois` PEUT-ELLE ENCORE PORTER UNE CORRECTION : elle n'est pas partie, et elle se depose encore (`trop_tard`).
fn peut_porter(ctx: &Contexte, lignes: &[envois::journal::Ligne], mois: Mois) -> R<bool> {
    Ok(!du_mois_dans(ctx, lignes, mois, None)?.partie() && !trop_tard(ctx, mois)?)
}

/// LES MOIS SAISIS JUSQU'A `jusqu_a` QUI SE CORRIGENT AILLEURS QUE DANS LEUR DSN
/// (`declarations::produire_regularisations::se_corrige_ailleurs`), chacun avec la DSN qui porte ses corrections
/// (`dsn_qui_porte`) et, quand elle est d'un mois lu, les corrections qui attendent d'y etre portees
/// (`engagement::etats::corrections_qui_attendent`, calculees ici une fois pour le geste) : ce que lisent les etats d'un
/// mois (`engagement::etats::verses_du_mois`). Les mois d'apres `jusqu_a` (le dernier mois que l'etat lit ; `None` : il
/// les lit tous) ne se lisent pas : un etat ne demande que ce qu'il montre, et un mois ne porte que les corrections des
/// mois d'avant lui. Un mois dont la DSN qui le porte est d'apres `jusqu_a` ne calcule rien : seuls ceux qu'un mois lu
/// porte se calculent. `journal` : le journal lu une fois par le geste, ses lignes et ses departs. Un mois dont on ne
/// sait pas dire ou il se corrige, ou dont les corrections ne se calculent pas (son echeance ne se calcule pas, le NIC qui
/// attend, une valeur des fiches qui attend) le dit (`PorteursDesCorrections::ne_se_lit_pas`) et ne ferme pas les
/// autres ; une panne remonte, elle ne se deguise pas en manque (`Echec::dit_un_manque`).
pub fn porteurs_des_corrections(ctx: &Contexte, journal: &envois::journal::Journal, jusqu_a: Option<Mois>) -> R<engagement::etats::PorteursDesCorrections> {
    porteurs_des_corrections_de(ctx, journal, jusqu_a, None)
}

/// `porteurs_des_corrections`, dont les corrections qui attendent sont celles du seul salarie `seul` (`None` : de tous) :
/// ce qu'une carte dit du trop-percu de son salarie (`engagement::trop_percu::trop_percus`).
pub fn porteurs_des_corrections_de(ctx: &Contexte, journal: &envois::journal::Journal, jusqu_a: Option<Mois>, seul: Option<&droit::contexte::IdSalarie>) -> R<engagement::etats::PorteursDesCorrections> {
    let departs = &journal.departs;
    let compagnie = engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let mut porteurs = engagement::etats::PorteursDesCorrections::jusqu_a(jusqu_a);
    let saisis: std::collections::BTreeSet<Mois> =
        engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?.into_iter().filter(|m| jusqu_a.is_none_or(|j| *m <= j)).collect();
    let (Some(premier), Some(dernier)) = (saisis.first().copied(), saisis.last().copied()) else {
        return Ok(porteurs);
    };
    // Ce qui ne se lit pas d'un etat de DSN : un manque se dit sur les mois qu'il touche, une panne remonte.
    let ou_phrase = |r: R<Mois>| -> R<Result<Mois, String>> {
        match r {
            Ok(p) => Ok(Ok(p)),
            Err(e) if !e.dit_un_manque() => Err(e),
            Err(e) => Ok(Err(e.phrase)),
        }
    };
    // La DSN qui porte les corrections de `m`, en descendant depuis le dernier mois : celle de `m + 1` si elle peut
    // encore la porter (`peut_porter`), sinon celle qui porte les corrections de `m + 1` (`dsn_qui_porte_dans`).
    let mut porteur = ou_phrase(dsn_qui_porte_dans(ctx, &journal.lignes, dernier))?;
    let mut m = dernier;
    loop {
        if saisis.contains(&m) {
            let lu = (|| -> R<Option<(Mois, Option<engagement::etats::CorrectionsQuiAttendent>)>> {
                if !declarations::produire_regularisations::se_corrige_ailleurs(ctx, departs, m)? {
                    return Ok(None);
                }
                let p = porteur.clone().map_err(|phrase| socle::refus!("{}", phrase))?;
                if jusqu_a.is_some_and(|j| p > j) {
                    return Ok(Some((p, None)));
                }
                Ok(Some((p, Some(engagement::etats::corrections_qui_attendent(ctx, &compagnie, m, p, departs, seul)?))))
            })();
            match lu {
                Ok(None) => {}
                Ok(Some((p, None))) => porteurs.porte_plus_loin(m, p),
                Ok(Some((p, Some(attente)))) => porteurs.porte(m, p, attente),
                Err(e) if !e.dit_un_manque() => return Err(e),
                Err(e) => porteurs.ne_se_lit_pas(m, e.phrase),
            }
        }
        if m == premier {
            break;
        }
        porteur = match peut_porter(ctx, &journal.lignes, m) {
            Ok(false) => porteur,
            Ok(true) => Ok(m),
            Err(e) if !e.dit_un_manque() => return Err(e),
            Err(e) => Err(e.phrase),
        };
        m = m.precedent();
    }
    Ok(porteurs)
}

/// LE PREMIER MOIS DONT LA COMPAGNIE DOIT UNE DSN, quand on le sait. Une compagnie neuve n'est en retard de rien : le
/// premier mois du est celui de sa premiere embauche (`premiere_embauche` de la fiche Employeur) ; sans cette date, une
/// compagnie qui n'a ni paie saisie ni DSN au journal n'a encore rien a declarer avant le mois courant (des fiches ne
/// sont pas un passe). `None` : rien ne borne -- une compagnie qui a deja des paies ou des declarations.
pub fn premier_mois_du(ctx: &Contexte) -> R<Option<Mois>> {
    if let Some(j) = ctx.entreprise.premiere_embauche.dite() {
        return Ok(Some(Mois::du_jour(j)));
    }
    if !engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?.is_empty() {
        return Ok(None);
    }
    let journal = envois::journal::lu(&ctx.racine)?;
    if journal.lignes.iter().any(|l| l.acte() == documents::Acte::Dsn) {
        return Ok(None);
    }
    Ok(Some(ctx.aujourdhui.mois_civil()))
}

/// LA DSN DE `mois` EST-ELLE DUE pour l'etablissement `nic` (`Null` : le principal) ? « La DSN est mensuelle et
/// produite par établissement employeur. Par principe, elle est générée par l'acte de paie et liée à la présence de
/// salariés [...]. A défaut, une DSN Sans individu devra être produite » (cahier technique DSN 2026.1, § 2.4,
/// `atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt` l. 2291-2309) : elle est due chaque mois,
/// avec ou sans salarie, a partir du premier mois du (`premier_mois_du`), tant qu'elle reste a faire
/// (`EtatDsn::a_faire`). LE SEUL ENDROIT QUI LE DIT : l'echeancier, les rappels et le panneau des etapes le lisent.
pub fn due(ctx: &Contexte, mois: Mois, nic: Option<&Nic>) -> R<bool> {
    if premier_mois_du(ctx)?.is_some_and(|p| mois < p) {
        return Ok(false);
    }
    Ok(du_mois(ctx, mois, nic)?.a_faire())
}
