//! `journal-reprise` (dire) et `journal-reprendre` (ecrire) : remettent au journal les depots DSN que
//! les retours archives (`retours/*.xml`) attestent. `journal-reprise` DIT ce qu'elle ferait. Aucun reseau,
//! aucun depot ; pas de mot de passe (rien ne part).
//!
//! Idempotente : un flux deja au journal est saute. Une ligne reprise porte la date du depot (lue dans la piece)
//! et sa `origine` (`retours/<piece>`) : c'est une reconstitution, pas un acte de ce logiciel.
//!
//! Un bilan qui ne se lit pas se rend a noter (`retours::PieceIllisible`), et les autres passent ; un fichier que le
//! disque ne rend pas arrete la reprise ; un XML bien forme qui n'est pas un bilan de depot est saute sans bruit : le
//! dossier melange des retours de toutes natures.
//!
//! UN DEPOT QUE LES RETOURS ATTESTENT EST UN DEPOT (sinon un mois importe se dit en retard alors qu'il est deja
//! declare) : le releve des retours et l'import remettent d'eux-memes au journal ce que les bilans archives attestent
//! (`reprendre_les_depots`), comme l'effectif se refait seul des retours 118. Un test que ce logiciel n'a pas envoye reste dehors (voir `reprise`).

use droit::fiche::Lue as _;
use droit::fiche::Nir;
use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::contexte::{Contexte, IdSalarie};
use socle::echec::R;
use socle::echec::Classe;
use socle::fichiers::NomDeFichier;
use socle::mois::Mois;
use socle::paris::{InstantOuJour, Moment};
use crate::etats::AvecIncidents;
use socle::mode::Mode;
use crate::journal::{self, DetailDsn, Envoi, Ligne};
use crate::retours::{Bilan, IdDeFlux, Reception, Verdict};

/// La reponse d'une ligne reprise sans certificat de conformite : le journal ecrit la reponse en texte
/// (`journal::Envoi::reponse`), et la plate-forme n'en a pas dit.
const SANS_CERTIFICAT: &str = "";

/// Le depot que le bilan dit accepte : l'etat de la declaration, sinon celui de l'envoi, est OK.
fn accepte(b: &Bilan) -> bool {
    b.verdict() == Some(Verdict::Ok)
}

/// Un depot dont une piece de `retours/` temoigne.
struct Atteste {
    flux: IdDeFlux,
    bilan: Bilan,
    pieces: Vec<NomDeFichier>,
    deja: bool,
}

/// Les fichiers d'un dossier des retours dont le nom passe `garder`, tries ; aucun sans dossier.
fn fichiers_du_dossier(dossier: &Path, garder: impl Fn(&str) -> bool) -> R<Vec<(NomDeFichier, PathBuf)>> {
    let lecture = match std::fs::read_dir(dossier) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque)),
    };
    let mut noms = Vec::new();
    for e in lecture {
        let e = e.map_err(|x| socle::echec::du_disque(&dossier, &x).reclasser(Classe::Disque))?;
        let nom = NomDeFichier::du(&e.path())?;
        if garder(nom.texte()) && e.path().is_file() {
            noms.push((nom, e.path()));
        }
    }
    noms.sort();
    Ok(noms)
}

/// CE QU'UNE REPRISE REGARDE : tous les depots attestes (la route qui les dit, deja au journal compris), ou ceux que le
/// journal ne porte pas (un releve, un import) : le nom d'une archive dit son flux, et celle d'un
/// depot connu ne s'ouvre pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepotsRegardes {
    Tous,
    AbsentsDuJournal,
}

/// L'archive `nom` peut-elle dire un depot que `regardes` demande ? Un bilan de depot est de nature 10 ou 11 ; un nom qui
/// n'a pas la forme d'une archive se lit. Un nom d'archive ancien porte le debut de son flux.
fn a_ouvrir(nom: &str, connus: &[IdDeFlux], regardes: DepotsRegardes) -> bool {
    use crate::retours::{archive_de_nature, NatureDuRetour};
    let Some(flux) = crate::releve_retours::flux_de_l_archive(nom) else { return true };
    let d_un_depot = [NatureDuRetour::AccuseDEnregistrement, NatureDuRetour::CertificatDeConformite].into_iter().any(|n| archive_de_nature(nom, n));
    d_un_depot && (regardes == DepotsRegardes::Tous || !connus.iter().any(|c| c.texte().starts_with(flux)))
}

/// Les depots que les bilans archives attestent, parmi ceux que `regardes` demande. Un bilan de depot (nature 10 ou 11)
/// qui ne se lit pas se rend ; une piece d'une autre nature n'est pas un bilan : son lecteur la lit.
fn depots_attestes(ctx: &Contexte, regardes: DepotsRegardes) -> R<(Vec<Atteste>, Vec<crate::retours::PieceIllisible>)> {
    use crate::retours::NatureDuRetour;
    let connus: Vec<IdDeFlux> = journal::lire(&ctx.racine, None, None, None)?.iter().filter_map(Ligne::flux).cloned().collect();
    let dossier = ctx.racine.join(crate::retours::RETOURS);
    std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    let mut par_flux: Vec<(IdDeFlux, Vec<(Bilan, NomDeFichier)>)> = vec![];
    let mut illisibles = vec![];
    for (nom, p) in fichiers_du_dossier(&dossier, |n| n.ends_with(".xml") && a_ouvrir(n, &connus, regardes))? {
        let octets = disque::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e))?;
        let b = match crate::retours::bilan_d_octets(&octets) {
            Ok(Some(b)) => b,
            Ok(None) => continue,
            Err(e) => {
                let bilan = [NatureDuRetour::AccuseDEnregistrement, NatureDuRetour::CertificatDeConformite].into_iter().find(|n| crate::retours::archive_de_nature(nom.texte(), *n));
                if let Some(nature) = bilan {
                    illisibles.push(crate::retours::PieceIllisible::de(nature, &p, e)?);
                }
                continue;
            }
        };
        match par_flux.iter_mut().find(|(f, _)| *f == b.flux) {
            Some((_, l)) => l.push((b, nom.clone())),
            None => par_flux.push((b.flux.clone(), vec![(b, nom.clone())])),
        }
    }
    let mut out: Vec<Atteste> = Vec::new();
    for (flux, couples) in par_flux {
        let bilans: Vec<Bilan> = couples.iter().map(|(b, _)| b.clone()).collect();
        let mut pieces: Vec<NomDeFichier> = couples.into_iter().map(|(_, n)| n).collect();
        pieces.sort();
        // Chaque flux a au moins un bilan : il ne s'y range que par lui.
        let Some(bilan) = crate::retours::fusionner_bilans(&bilans) else { continue };
        out.push(Atteste { deja: connus.contains(&flux), flux, bilan, pieces });
    }
    out.sort_by(|a, b| a.bilan.recu_le.cmp(&b.bilan.recu_le));
    Ok((out, illisibles))
}

/// UN DEPOT QUE LES RETOURS ATTESTENT, tel que la reprise le montre : son flux, quand il a ete recu, le mois qu'il
/// declare, reel ou test, accepte ou non, si son verdict est connu, le logiciel qui l'a depose, ses pieces, et s'il est
/// deja au journal. Ce que le bilan ne dit pas est vide.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DepotVu {
    pub flux: IdDeFlux,
    pub quand: Option<Reception>,
    pub mois: Option<Mois>,
    pub mode: Mode,
    pub accepte: bool,
    pub verdict_connu: bool,
    pub logiciel: Option<String>,
    pub pieces: Vec<NomDeFichier>,
    pub deja: bool,
}

/// UN DEPOT MIS DE COTE PARCE QUE SON BILAN NE DIT PAS S'IL ETAIT REEL OU DE TEST (`Bilan::essai_reel` vide) : la
/// reprise ne lui donne pas de mode (regle 1), elle le nomme, par son flux et ses pieces.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DepotSansMode {
    pub flux: IdDeFlux,
    pub pieces: Vec<NomDeFichier>,
}

/// CE QUE LA REPRISE REND : les depots trouves, ceux qu'elle ajoute (ou ajouterait), ceux deja au journal, ceux qu'elle
/// ne peut dater, ceux dont le bilan ne dit pas le mode, si elle a ecrit, et combien de retours se sont ranges en face.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reprise {
    pub trouves: Vec<DepotVu>,
    pub ajoutes: Vec<DepotVu>,
    pub deja: Vec<DepotVu>,
    pub sans_mois: Vec<DepotVu>,
    pub sans_mode: Vec<DepotSansMode>,
    pub ecrit: bool,
    pub rattaches: usize,
}

/// `journal-reprise` (`ecrire` faux) dit ce qu'elle ferait, `journal-reprendre` (`ecrire` vrai) l'ecrit ; `qui` signe les lignes reprises,
/// `regardes` : tous les depots, ou ceux que le journal ne porte pas. Rend le rapport, et les
/// incidents que le rattachement des retours a releves (`moteur` les note).
pub fn reprise(ctx: &Contexte, regardes: DepotsRegardes, ecrire: bool, qui: &str) -> AvecIncidents<Reprise> {
    let (mut incidents, mut illisibles) = (Vec::new(), Vec::new());
    let resultat = reprise_et_incidents(ctx, regardes, ecrire, qui, &mut incidents, &mut illisibles);
    AvecIncidents { resultat, incidents, illisibles }
}

/// L'heure qu'une ligne reprise d'un bilan porte : la date et l'heure de reception que le bilan dit (`Bilan::recu_le`),
/// ramenees a la seconde de Paris (`Reception::au_journal`) ; `None` : la ligne ne saurait pas dire QUAND.
fn heure_du_bilan(b: &Bilan) -> Option<InstantOuJour> {
    b.recu_le.as_ref().and_then(Reception::au_journal)
}

fn reprise_et_incidents(
    ctx: &Contexte,
    regardes: DepotsRegardes,
    ecrire: bool,
    qui: &str,
    incidents: &mut Vec<crate::etats::IncidentDeRetour>,
    pieces_illisibles: &mut Vec<crate::retours::PieceIllisible>,
) -> R<Reprise> {
    let (attestes, illisibles) = depots_attestes(ctx, regardes)?;
    let mut rapport = Reprise { trouves: vec![], ajoutes: vec![], deja: vec![], sans_mois: vec![], sans_mode: vec![], ecrit: ecrire, rattaches: 0 };
    pieces_illisibles.extend(illisibles);
    let mut a_ecrire: Vec<(&Atteste, Mode)> = Vec::new();
    for d in &attestes {
        let b = &d.bilan;
        let Some(mode) = b.essai_reel else {
            rapport.sans_mode.push(DepotSansMode { flux: d.flux.clone(), pieces: d.pieces.clone() });
            continue;
        };
        // UN TEST QUE CE LOGICIEL N'A PAS ENVOYE NE S'AFFICHE PAS ET NE SE REPREND PAS : sous le
        // meme compte net-entreprises, les essais de l'atelier (ligne de commande, `moteur --dev`, seances du nuage)
        // reviennent dans les retours de la compagnie. Un test n'engage rien : absent du journal, il vient d'ailleurs.
        // Il compte pourtant pour l'ordre (`ordre_signalements::dernier_ordre_des_mensuelles`, lu en silence). Un REEL
        // absent du journal est un depot de la compagnie (l'atelier n'en fait jamais) : il se reprend.
        if mode == Mode::Test && !d.deja {
            continue;
        }
        let vue = DepotVu {
            flux: d.flux.clone(),
            quand: b.recu_le.clone(),
            mois: b.mois,
            mode,
            accepte: accepte(b),
            verdict_connu: b.etat_declaration.is_some(),
            logiciel: b.logiciel.clone(),
            pieces: d.pieces.clone(),
            deja: d.deja,
        };
        rapport.trouves.push(vue.clone());
        if d.deja {
            rapport.deja.push(vue);
            continue;
        }
        if heure_du_bilan(b).is_none() {
            // Sans date, la ligne ne saurait pas dire QUAND : on refuse plutot que de dater d'aujourd'hui.
            rapport.sans_mois.push(vue);
            continue;
        }
        rapport.ajoutes.push(vue);
        a_ecrire.push((d, mode));
    }
    if !ecrire {
        return Ok(rapport);
    }
    for (d, mode) in a_ecrire {
        let b = &d.bilan;
        let (Some(quand), Some(piece)) = (heure_du_bilan(b), d.pieces.last()) else { continue };
        let detail = DetailDsn {
            logiciel: b.logiciel.clone(),
            type_declaration: b.type_declaration,
            fraction: b.fraction,
            ordre: b.ordre,
            salaries: b.salaries,
            contrats: b.contrats.map(|n| n.to_string()),
            etat_envoi: b.etat_envoi.map(|v| v.code().to_string()),
            etat_declaration: b.etat_declaration,
            verdict_connu: Some(b.etat_declaration.is_some()),
            pieces: Some(d.pieces.clone()),
            ..DetailDsn::nouveau(true)
        };
        let reponse = match &b.certificat {
            Some(c) => c.as_str(),
            None => SANS_CERTIFICAT,
        };
        let mut e = Envoi::nouveau(mode, qui, accepte(b), "net-entreprises", reponse, detail);
        e.mois = b.mois;
        e.flux = Some(d.flux.clone());
        journal::noter(&ctx.racine, Ligne::Dsn(e), None, journal::Datation::Lue { quand, origine: format!("retours/{}", piece) })?;
    }
    // Les retours deja archives se rangent en face des lignes qui viennent d'apparaitre -- par le flux.
    let p = ctx.racine.join(crate::retours::RETOURS).join("journal.json");
    if p.exists() {
        let retours: Vec<crate::retours::Annonce> =
            disque::forme::lire_fichier(&p, "Le journal des retours vus ne se lit pas.").map_err(|m| m.reclasser(Classe::Illisible))?;
        let r = crate::etats::rattacher_retours_ecrits(&ctx.racine, &retours);
        incidents.extend(r.incidents);
        pieces_illisibles.extend(r.illisibles);
        rapport.rattaches = r.resultat?;
    }
    Ok(rapport)
}

/// Remet au journal, sans qu'on le demande, les depots DSN que les retours archives attestent et que le journal ignore :
/// la reprise ecrite (`reprise` avec `ecrire`), par le releve des retours et par l'import. Rend le nombre de lignes
/// ajoutees. Idempotente (par le flux).
pub fn reprendre_les_depots(ctx: &Contexte, qui: &str) -> AvecIncidents<usize> {
    let r = reprise(ctx, DepotsRegardes::AbsentsDuJournal, true, qui);
    AvecIncidents { resultat: r.resultat.map(|v| v.ajoutes.len()), incidents: r.incidents, illisibles: r.illisibles }
}

// ------------------------------------------------------------- la reprise du canal DPAE

/// Le NIR -> la cle de la fiche. Si deux fiches portent le meme NIR, la derniere gagne.
fn salarie_par_nir(ctx: &Contexte) -> Vec<(Nir, IdSalarie)> {
    let mut v: Vec<(Nir, IdSalarie)> = Vec::new();
    for (cle, s) in &ctx.salaries {
        let Some(nir) = s.nir.dite().cloned() else { continue };
        match v.iter_mut().find(|(n, _)| *n == nir) {
            Some(e) => e.1 = cle.clone(),
            None => v.push((nir, cle.clone())),
        }
    }
    v
}

/// `20260904-224552_nature41_WSxxxx~id12.txt` -> `WSxxxx` (`releve_retours::flux_de_l_archive`) ; aucun pour un nom qui
/// n'a pas cette forme, ni pour un flux qui n'a pas celle d'un flux.
fn flux_du_nom(nom: &str) -> Option<IdDeFlux> {
    IdDeFlux::lu(crate::releve_retours::flux_de_l_archive(nom)?)
}

/// Une embauche qu'un certificat de DPAE atteste : la cle du salarie, et son premier jour.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmbaucheAttestee {
    pub salarie: IdSalarie,
    pub debut: socle::date::Jour,
}

/// UNE DPAE QU'UN CERTIFICAT DE L'URSSAF ATTESTE (nature 41) : son flux (tel que le nom de la piece le porte), quand elle
/// a ete deposee et le mois de sa premiere embauche (quand le certificat les dit), la piece, et ses embauches.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DpaeAttestee {
    pub flux: IdDeFlux,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    pub quand: Option<Moment>,
    pub mois: Option<Mois>,
    pub piece: NomDeFichier,
    pub embauches: Vec<EmbaucheAttestee>,
}

/// Les DPAE dont `retours/dpae/` porte le certificat (nature 41). Une entree par FLUX, avec
/// les embauches qu'il declare ; les NIR qu'on ne sait rattacher a aucune fiche sont DITS, jamais devines. LECTURE PURE.
pub fn embauches_attestees(ctx: &Contexte) -> R<(Vec<DpaeAttestee>, Vec<String>)> {
    let dossier = crate::releve_retours::CanalDesRetours::Dpae.chemin(&ctx.racine);
    let par_nir = salarie_par_nir(ctx);
    let (mut sortie, mut inconnus): (Vec<DpaeAttestee>, Vec<String>) = (vec![], vec![]);
    for (nom, p) in fichiers_du_dossier(&dossier, |n| crate::retours::archive_de_nature(n, crate::retours::NatureDuRetour::CertificatDpae))? {
        let octets = disque::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
        let texte: String = octets.iter().map(|&b| b as char).collect();
        let (mut embauches, mut quand, mut mois) = (Vec::new(), None, None);
        for ligne in declarations::dpae::relire(&texte)? {
            let (Some(nir), Some(debut)) = (ligne.identite.nir.clone(), ligne.date_embauche) else { continue };
            let iso = debut.iso();
            let Some((_, cle)) = par_nir.iter().find(|(n, _)| *n == nir) else {
                // On ne devine pas qui c'est : un NIR qu'on ne reconnait pas est peut-etre une fiche archivee sous une autre cle, ou
                // une declaration faite pour quelqu'un d'autre.
                inconnus.push(format!("NIR {} ({}), embauche du {}", nir, nom, iso));
                continue;
            };
            if mois.is_none() {
                mois = Some(Mois::du_jour(&debut));
            }
            embauches.push(EmbaucheAttestee { salarie: cle.clone(), debut });
            // L'horodatage de la premiere embauche reconnue.
            if quand.is_none() {
                quand = ligne.horodatage;
            }
        }
        let Some(flux) = flux_du_nom(nom.texte()) else { continue };
        if !embauches.is_empty() {
            sortie.push(DpaeAttestee { flux, quand, mois, piece: nom.clone(), embauches });
        }
    }
    sortie.sort_by(|a, b| a.quand.cmp(&b.quand));
    Ok((sortie, inconnus))
}

/// Une DPAE attestee telle que la reprise la montre : son flux entier, reel ou test et `accepte` (ce que son bilan
/// dit), deja au journal ou non.
#[cfg(feature = "atelier")]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DpaeVue {
    #[serde(flatten)]
    pub attestee: DpaeAttestee,
    pub mode: Mode,
    pub accepte: bool,
    pub deja: bool,
}

/// Ce que la reprise du canal DPAE rend.
#[cfg(feature = "atelier")]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RepriseDpae {
    pub trouves: Vec<DpaeVue>,
    pub ajoutes: Vec<DpaeVue>,
    pub deja: Vec<DpaeVue>,
    /// Les DPAE qu'aucun bilan ne dit reelles ou de test : mises de cote, nommees (regle 1).
    pub sans_mode: Vec<DpaeAttestee>,
    /// Les DPAE dont ni le certificat ni le bilan ne disent quand elles sont parties : mises de cote, nommees.
    pub sans_date: Vec<DpaeAttestee>,
    pub inconnus: Vec<String>,
    pub ecrit: bool,
}

/// Remet au journal les DPAE que les certificats de l'Urssaf attestent. Memes formes
/// et memes regles que la reprise DSN : `ecrire` a faux par defaut (elle DIT), idempotente par le flux, chaque ligne porte `origine`.
/// Aucun reseau, aucun depot, pas de mot de passe.
/// Elle sert l'outil de l'atelier `moteur-atelier journal --dpae` (`atelier::commandes::outils::journal`) : pas un geste de l'ecran.
#[cfg(feature = "atelier")]
pub fn reprise_dpae(ctx: &Contexte, ecrire: bool, qui: &str) -> R<RepriseDpae> {
    let (attestees, inconnus) = embauches_attestees(ctx)?;
    let connus: Vec<IdDeFlux> = journal::lire(&ctx.racine, None, None, None)?.iter().filter_map(Ligne::flux).cloned().collect();

    // Le bilan XML du meme flux, quand il est la : il porte l'idflux ENTIER et dit si le depot etait reel ou de test.
    let dossier = crate::releve_retours::CanalDesRetours::Dpae.chemin(&ctx.racine);
    let mut bilans: Vec<(IdDeFlux, Vec<Bilan>)> = Vec::new();
    for (_, p) in fichiers_du_dossier(&dossier, |n| n.ends_with(".xml"))? {
        let octets = disque::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
        let Some(b) = crate::retours::bilan_si_xml(&octets)? else { continue };
        match bilans.iter_mut().find(|(f, _)| *f == b.flux) {
            Some((_, l)) => l.push(b),
            None => bilans.push((b.flux.clone(), vec![b])),
        }
    }

    let mut rapport = RepriseDpae { trouves: vec![], ajoutes: vec![], deja: vec![], sans_mode: vec![], sans_date: vec![], inconnus, ecrit: ecrire };
    let mut dates: Vec<InstantOuJour> = Vec::new();
    for e in attestees {
        // Le nom de fichier tronque le flux ; le bilan XML porte l'entier. On rattache par prefixe, et on garde l'entier quand on le trouve.
        let entier = match bilans.iter().find(|(f, _)| f.texte().starts_with(e.flux.texte())) {
            Some((f, _)) => f.clone(),
            None => e.flux.clone(),
        };
        let b = bilans.iter().find(|(f, _)| *f == entier).and_then(|(_, l)| crate::retours::fusionner_bilans(l));
        // Le mode, reel ou test, seul un bilan le dit : une DPAE sans bilan, ou dont le bilan ne le dit pas, se met de
        // cote (regle 1).
        let Some((mode, accepte_)) = b.as_ref().and_then(|b| b.essai_reel.map(|m| (m, accepte(b)))) else {
            rapport.sans_mode.push(DpaeAttestee { flux: entier, ..e });
            continue;
        };
        // Quand elle est partie : l'heure que le certificat dit, sinon la reception que son bilan dit. Sans l'une ni
        // l'autre, la ligne ne saurait pas dire QUAND : elle se met de cote, comme une DSN reprise sans date.
        let Some(quand) = e.quand.map(InstantOuJour::from).or_else(|| b.as_ref().and_then(heure_du_bilan)) else {
            rapport.sans_date.push(DpaeAttestee { flux: entier, ..e });
            continue;
        };
        let deja = connus.contains(&entier);
        let vue = DpaeVue { attestee: DpaeAttestee { flux: entier, ..e }, mode, accepte: accepte_, deja };
        rapport.trouves.push(vue.clone());
        if deja {
            rapport.deja.push(vue);
        } else {
            rapport.ajoutes.push(vue);
            dates.push(quand);
        }
    }

    if ecrire {
        for (vue, quand) in rapport.ajoutes.iter().zip(dates) {
            let a = &vue.attestee;
            let embauches = a
                .embauches
                .iter()
                .map(|x| Ok(crate::journal::EmbaucheDeclaree { salarie: x.salarie.clone(), numero: None, contrat: socle::date::PeriodeOuverte::du(x.debut, None)? }))
                .collect::<R<Vec<_>>>()?;
            let detail = crate::journal::DetailDpae { embauches, ..crate::journal::DetailDpae::nouveau(true, true) };
            let mut e = Envoi::nouveau(vue.mode, qui, vue.accepte, "urssaf-dpae", SANS_CERTIFICAT, detail);
            e.mois = a.mois;
            e.flux = Some(a.flux.clone());
            journal::noter(&ctx.racine, Ligne::Dpae(e), None, journal::Datation::Lue { quand, origine: format!("retours/dpae/{}", a.piece) })?;
        }
    }
    Ok(rapport)
}
