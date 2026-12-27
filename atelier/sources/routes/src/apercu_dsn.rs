//! `depot-apercu` pour une DSN : ce qui partirait, en clair, sans rien envoyer ni demander -- le fichier lu, son
//! annule-et-remplace, et ce qu'il declare compare aux engagements valides du mois, contrat par contrat.
//!
//! Aucun reseau, aucun mot de passe, aucune ecriture de ce module.
//!
//! Les pieces reprises du reste du moteur : `Moteur::etat_remplacement` (l'annule-et-
//! remplace d'un etablissement), `engagement::etats::validees_du_mois` et
//! `ecrire_documents::paies_aux_numeros_declares` (les paies validees, numerotees), `dsn_lue::lire` (la lecture du
//! fichier), `etats::{deja_depose, repetition}` (le journal).
//!
//! Un nombre `NaN`, `Infinity`, ou dont l'exposant sortirait des 28 chiffres de `rust_decimal`, se refuse comme un
//! nombre illisible.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use declarations::dsn::MesureDActivite;
use declarations::dsn_ecrite::TraceDeLaDsn;
use declarations::dsn_lue::{ContratDeclare, DsnLue, Mesures};
use documents::ecrire_documents::paies_aux_numeros_declares;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use droit::natures::{Fraction, IdentifiantDeDeclaration, NumeroDOrdre, TypeDActivite};
use engagement::calcul::Paie;
use envois::etats;
use socle::echec::{Echec, R};
use socle::mode::Mode;
use socle::mois::Mois;
use socle::grandeurs::{Cachets, Heures, Jours, Montant};

use crate::depots::lire_octets;
use socle::fichiers::NomDeFichier;
use crate::etapes::Moteur;
use socle::ecran::Pastille;

/// Les paies validees du mois, a leurs numeros declares.
fn saisie_aux_numeros_declares(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois) -> R<Vec<Paie>> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    paies_aux_numeros_declares(ctx, compagnie, mois, engagement::etats::DeQui::TousEnsemble, &departs).map(|t| t.1)
}

// ------------------------------------------------------------------ recapitulatif_dsn

/// Un contrat du fichier (`DsnLue`), et ce qu'il declare pour le mois et en rappel d'un mois deja declare. Son numero
/// (S21.G00.40.009) est obligatoire : un contrat qui ne le porte pas ne se lit pas.
struct MesuresDuContrat<'a> {
    contrat: &'a ContratDeclare,
    numero: engagement::numeros::NumeroContrat,
    mois: Mesures,
    rappel: Mesures,
}

impl<'a> MesuresDuContrat<'a> {
    fn de(d: &DsnLue, c: &'a ContratDeclare) -> R<MesuresDuContrat<'a>> {
        let numero = c.numero.clone().ok_or_else(|| socle::refus!("Un contrat du fichier ne porte pas son numéro (S21.G00.40.009)."))?;
        Ok(MesuresDuContrat { mois: d.mesures(c.individu, &numero, false), rappel: d.mesures(c.individu, &numero, true), contrat: c, numero })
    }
}

/// Un texte de la paie ou du fichier dans la phrase d'un ecart : entre guillemets, « rien » quand il n'est pas dit.
fn en_mots(t: Option<&str>) -> String {
    match t {
        Some(t) => format!("« {} »", t),
        None => "rien".to_string(),
    }
}

/// CE QU'UN CONTRAT DU FICHIER DIT AUTREMENT QUE LA PAIE `p` QUI LE PORTE : son brut, ses mesures d'activite, son emploi.
fn ecarts_a_la_paie(p: &Paie, m: &Mesures, c: &ContratDeclare) -> R<Vec<String>> {
    let mut ecarts = Vec::new();
    // Le brut que la paie declare en 51 de type 001 (`dsn::brut_du_51` : abattu sous deduction forfaitaire specifique), a
    // deux decimales.
    let brut = declarations::dsn::brut_du_51(p)?.au_centime();
    let dit = socle::grandeurs::ecrit::norme::montant;
    match m.brut.map(Montant::au_centime) {
        Some(f) if f == brut => {}
        Some(f) => ecarts.push(format!("brut : la paie dit {}, le fichier {}", dit(brut), dit(f))),
        None => ecarts.push(format!("brut : la paie dit {}, le fichier n'en déclare pas", dit(brut))),
    }
    // Les mesures du travail remunere (type 01) que la DSN ecrit pour cette paie (`dsn::mesures_d_activite`).
    let (mut jours, mut cachets, mut heures) = (Jours::ZERO, Cachets::ZERO, Heures::ZERO);
    for (t, valeur, _) in declarations::dsn::mesures_d_activite(p)? {
        if t != TypeDActivite::TravailRemunere {
            continue;
        }
        match valeur {
            MesureDActivite::Heures(h) => heures += h,
            MesureDActivite::Jours(j) => jours += j,
            MesureDActivite::Cachets(c) => cachets += c,
            // Une paie ne declare pas d'unites (`droit::natures::Mesure`), et `dsn_lue::Mesures` n'en compte pas.
            MesureDActivite::Unites(_) => {}
        }
    }
    // Chaque mesure de la paie face a celle du fichier, dans sa grandeur.
    fn ecart<G: socle::grandeurs::Grandeur + PartialEq>(ecarts: &mut Vec<String>, quoi: &str, paie: G, fichier: G) {
        if paie != fichier {
            let dit = socle::grandeurs::ecrit::sans_zero::dit::<G>;
            ecarts.push(format!("{} : la paie dit {}, le fichier {}", quoi, dit(paie), dit(fichier)));
        }
    }
    ecart(&mut ecarts, "jours", jours, m.jours);
    ecart(&mut ecarts, "cachets", cachets, m.cachets);
    ecart(&mut ecarts, "heures", heures, m.heures);
    let emploi = p.salarie.emploi.en_texte();
    if emploi != c.emploi.emploi {
        ecarts.push(format!("emploi : la paie dit {}, le fichier {}", en_mots(emploi.as_deref()), en_mots(c.emploi.emploi.as_deref())));
    }
    Ok(ecarts)
}

/// `recapitulatif_dsn` : ce que la DSN declare, contrat par contrat, comparé aux contrats saisis de l'etablissement `nic`
/// (tous sans etablissement). La paie du mois qui ne se lit pas (ou l'etablissement d'un salarie) ne se compare pas, et
/// la phrase le dit.
fn recapitulatif_dsn(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, d: &DsnLue, mois: Mois, nic: Option<&droit::fiche::Nic>) -> R<RecapDsn> {
    let mut sans_comparaison: Option<Echec> = None;
    let liste = match saisie_aux_numeros_declares(ctx, compagnie, mois) {
        Ok(l) => l,
        Err(m) => {
            sans_comparaison = Some(m);
            Vec::new()
        }
    };
    // `par_numero` : (matricule, numero) -> paie, dans l'ordre ou les contrats sont apparus (`ordre`). Un numero est
    // unique pour un individu, pas pour la compagnie (CCH-12, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`) :
    // le contrat du fichier se retrouve par l'individu qui le porte (`ContratDeclare::individu`), son matricule
    // (S21.G00.30.019, que toute DSN du logiciel ecrit : `dsn::bloc_individu`), et son numero.
    let mut ordre: Vec<(Option<droit::fiche::Matricule>, engagement::numeros::NumeroContrat)> = Vec::new();
    let mut par_numero: HashMap<(Option<droit::fiche::Matricule>, engagement::numeros::NumeroContrat), usize> = HashMap::new();
    for (i, p) in liste.iter().enumerate() {
        if let Some(nic) = nic {
            match droit::bareme::etablissement_de(&ctx.entreprise, &p.salarie) {
                Ok(e) if e == *nic => {}
                Ok(_) => continue,
                Err(m) => {
                    sans_comparaison = Some(m);
                    break;
                }
            }
        }
        let numero = p.engagement.numero.as_ref().ok_or_else(|| socle::refus!("La paie du contrat du {} n'a pas de numéro de contrat.", p.engagement.contrat().debut().jj_mm_aaaa()))?.clone();
        let n = (p.salarie.code_salarie.dite().cloned(), numero);
        if !par_numero.contains_key(&n) {
            ordre.push(n.clone());
        }
        par_numero.insert(n, i);
    }
    let compare = sans_comparaison.is_none() && !liste.is_empty();
    let mut vus: HashSet<(Option<droit::fiche::Matricule>, engagement::numeros::NumeroContrat)> = HashSet::new();
    let mut ecarts = Vec::new();
    let (mut n_contrats, mut n_corrections) = (0usize, 0usize);
    for (individu, sal) in d.individus.iter().enumerate() {
        let nom = [sal.identite.nom.as_deref(), sal.identite.prenoms.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        for c in d.contrats_de(individu).map(|c| MesuresDuContrat::de(d, c)).collect::<R<Vec<MesuresDuContrat>>>()? {
            let cle = (sal.code_salarie.clone(), c.numero.clone());
            let p = par_numero.get(&cle).map(|&i| &liste[i]);
            vus.insert(cle);
            // Ses rappels d'un mois deja declare (`dsn_lue::Remuneration::rappel`) ne se comparent pas a la paie du mois ; un
            // contrat qui n'a que des rappels n'est pas un contrat du mois.
            if c.rappel.remunere {
                n_corrections += 1;
                if !c.mois.remunere {
                    continue;
                }
            }
            n_contrats += 1;
            let siens = match p {
                None if compare => vec!["aucune paie du mois ne porte ce contrat".to_string()],
                None => Vec::new(),
                Some(p) => ecarts_a_la_paie(p, &c.mois, c.contrat)?,
            };
            if !siens.is_empty() {
                ecarts.push(EcartDUnContrat { qui: format!("{} — contrat {}", nom, c.numero), dit: siens });
            }
        }
    }
    let n_ecarts = ecarts.len();
    let mut absents = Vec::new();
    for cle in &ordre {
        if vus.contains(cle) {
            continue;
        }
        let p = &liste[par_numero[cle]];
        let n = &cle.1;
        let dit = match p.salarie.nomme() {
            Some(x) => format!("{} — contrat {}, du {}", x, n, p.engagement.contrat().debut().jj_mm_aaaa()),
            None => format!("Contrat {}, du {}", n, p.engagement.contrat().debut().jj_mm_aaaa()),
        };
        absents.push(dit);
    }
    let conforme = compare && absents.is_empty() && n_ecarts == 0;
    let s = |n: usize| if n > 1 { "s" } else { "" };
    let phrase = if conforme {
        "Le fichier porte tous les contrats de la paie, tels qu'elle les dit.".to_string()
    } else if compare {
        let mut p = Vec::new();
        if !absents.is_empty() {
            let n = absents.len();
            p.push(format!("{} contrat{} de la paie manque{} au fichier.", n, s(n), if n > 1 { "nt" } else { "" }));
        }
        if n_ecarts > 0 {
            let dit = if n_ecarts > 1 { "disent" } else { "dit" };
            p.push(format!("{} contrat{} du fichier ne {} pas ce que dit la paie : réécrire le mois.", n_ecarts, s(n_ecarts), dit));
        }
        p.join(" ")
    } else if n_contrats == 0 && n_corrections == 0 {
        // Un mois sans salarie a sa DSN, « Sans individu » (cahier technique DSN 2026.1, § 2.4,
        // `atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt` l. 2291-2309).
        "Aucun salarié ce mois-ci : la DSN se dépose sans individu.".to_string()
    } else if let Some(m) = &sans_comparaison {
        format!("Le fichier ne se compare pas à la paie du mois : {}", m.phrase)
    } else {
        "Aucune paie validée ce mois-ci : le fichier ne se compare à rien.".to_string()
    };
    // L'etat de la comparaison : conforme, fait ; un ecart, un absent, ou une paie qui ne se compare pas (ce qui lui
    // manque se corrige), a faire ; rien a comparer (aucune paie validee, aucun salarie), une information.
    let etat = if conforme {
        socle::ecran::EtatDEcran::Fait
    } else if compare || sans_comparaison.is_some() {
        socle::ecran::EtatDEcran::AFaire
    } else {
        socle::ecran::EtatDEcran::Information
    };
    Ok(RecapDsn { ecarts, absents, n_contrats, n_corrections, phrase, etat })
}

// ------------------------------------------------------------------ l'apercu

/// CE QUE LA DSN DECLARE, COMPARE AUX CONTRATS SAISIS (`recapitulatif_dsn`) : ses contrats qui ne disent pas ce que dit la
/// paie, les contrats de la paie absents du fichier, combien de contrats du mois et de corrections d'un mois deja declare
/// il porte, la phrase de la comparaison et son etat. Ce que chaque contrat declare se lit dans « Voir la DSN »
/// (`fichier-de-la-declaration`).
#[derive(Debug)]
pub(crate) struct RecapDsn {
    ecarts: Vec<EcartDUnContrat>,
    absents: Vec<String>,
    n_contrats: usize,
    n_corrections: usize,
    phrase: String,
    etat: socle::ecran::EtatDEcran,
}

/// Un contrat du fichier qui ne dit pas ce que dit la paie : qui, et ses ecarts.
#[derive(Debug)]
struct EcartDUnContrat {
    qui: String,
    dit: Vec<String>,
}

/// Le recapitulatif, ou pourquoi il ne se lit pas.
#[derive(Debug)]
pub(crate) enum Recapitulatif {
    Lu(RecapDsn),
    Illisible { titre: &'static str, erreur: String },
}

/// L'ANNULE-ET-REMPLACE DU MOIS (`Moteur::etat_remplacement`), et si ce fichier remplace la DSN reelle deja partie.
#[derive(Debug, Serialize)]
pub(crate) struct RemplacementDuFichier {
    #[serde(flatten)]
    pub(crate) etat: crate::etapes::Remplacement,
    pub(crate) fichier_remplace: bool,
}

/// L'annule-et-remplace du mois de l'etablissement du fichier. Le fichier remplace la DSN partie quand il est un
/// annule-et-remplace (type 03 ou 05) d'un ordre plus grand que le dernier depose.
fn remplacement_du_fichier(m: &mut Moteur, trace: &TraceDeLaDsn) -> R<RemplacementDuFichier> {
    let r = m.etat_remplacement(trace.mois(), Some(&trace.etablissement))?;
    // Une declaration qui ne remplace pas, ou rien de depose : le fichier ne remplace rien.
    let remplace = trace.type_declaration.remplace() && r.deposee && r.dernier_ordre.is_none_or(|d| trace.ordre > d);
    Ok(RemplacementDuFichier { etat: r, fichier_remplace: remplace })
}

/// CE QUE LE FICHIER DSN DECLARE, en clair (`apercu_depot_dsn`) : son en-tete (ce qu'il ne dit pas est vide), ce qu'il
/// declare, s'il est deja depose (`deja_depose` : la ligne du journal), l'annule-et-remplace,
/// le recapitulatif et le test.
#[derive(Debug, Serialize)]
pub(crate) struct ApercuDsn {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub(crate) fichier: std::path::PathBuf,
    pub(crate) nom: String,
    pub(crate) mois: Mois,
    /// Le mode que le fichier dit (S10.G00.00.005).
    pub(crate) mode: Option<Mode>,
    pub(crate) signalement: bool,
    #[serde(rename = "nature")]
    pub(crate) nature_declaration: droit::nature_declaration::NatureDeLaDeclaration,
    pub(crate) libelle_nature: String,
    pub(crate) evenement: Option<socle::date::Jour>,
    pub(crate) type_declaration: Option<droit::type_declaration::TypeDeLaDeclaration>,
    pub(crate) libelle_type: Option<&'static str>,
    pub(crate) ordre: Option<NumeroDOrdre>,
    pub(crate) fraction: Option<Fraction>,
    pub(crate) remplace: Option<IdentifiantDeDeclaration>,
    pub(crate) constitution: Option<String>,
    pub(crate) siren: Option<droit::fiche::Siren>,
    pub(crate) salaries: usize,
    pub(crate) lignes: usize,
    pub(crate) pas_versements: usize,
    pub(crate) pas_bareme: usize,
    /// Il dit encore ce que disent les paies qu'il couvre (`depart::refabriquer`) ; non : il se refait.
    #[serde(skip)]
    pub(crate) a_jour: bool,
    pub(crate) deja_depose: Option<envois::ligne::Ligne>,
    pub(crate) remplacement: Option<RemplacementDuFichier>,
    #[serde(skip)]
    pub(crate) recapitulatif: Option<Recapitulatif>,
    pub(crate) repetition: etats::Repetition,
}

/// LE TITRE D'UN FICHIER DEJA DEPOSE EN REEL (`deja`, sa ligne du journal, `etats::deja_depose`) : `deposee` (« Déposée »,
/// « Déposé »), et quand.
pub(crate) fn deja_depose_le(deja: &envois::ligne::Ligne, deposee: &str) -> String {
    format!("{} le {}", deposee, deja.quand().dit())
}

impl ApercuDsn {
    /// SA LIGNE : ce qu'elle est, et ou elle en est ; puis une ligne par contrat ou le fichier et la paie ne disent pas la
    /// meme chose, ou que le fichier ne porte pas.
    pub(crate) fn rangs<C>(&self) -> Vec<crate::ecran::RangDeLEcran<C>> {
        use socle::ecran::EtatDEcran;
        use crate::ecran::RangDeLEcran;
        let pastille = match &self.deja_depose {
            Some(deja) => Pastille::de(EtatDEcran::Fait, &deja_depose_le(deja, if self.signalement { "déposé" } else { "déposée" })),
            None => crate::depots::pastille_du_test(self.repetition.etat),
        };
        let mut rangs = vec![RangDeLEcran { pastille: Some(pastille), ..RangDeLEcran::dit(self.ce_qu_elle_est(), Vec::new()) }];
        if let Some(Recapitulatif::Lu(r)) = &self.recapitulatif {
            let a_voir = |qui: &str, dit: Vec<String>, mots: &str| RangDeLEcran { pastille: Some(Pastille::de(EtatDEcran::AFaire, mots)), ..RangDeLEcran::dit(qui.to_string(), dit) };
            rangs.extend(r.ecarts.iter().map(|e| a_voir(&e.qui, e.dit.clone(), "pas ce que dit la paie")));
            rangs.extend(r.absents.iter().map(|qui| a_voir(qui, Vec::new(), "absent du fichier")));
        }
        rangs
    }

    /// CE QUI NE VA PAS, un encart par chose, et rien quand tout va : ce que le fichier dit compare a la paie, un fichier
    /// qui ne dit plus ce que disent les paies, la DSN deja partie qu'il remplace, le prelevement a la source sur la grille
    /// par defaut, chaque avertissement de son ecriture (`avertissements`), un test refuse, un fichier code envoi de test.
    /// DEJA DEPOSE EN REEL, ce qu'il fallait faire avant ne se dit plus : seulement que les paies ont change, ou ne disent
    /// pas la meme chose.
    pub(crate) fn encarts(&self, avertissements: &[crate::mois::AvisVu]) -> Vec<crate::Encart> {
        use socle::ecran::EtatDEcran;
        use crate::Encart;
        let mut e: Vec<Encart> = Vec::new();
        match &self.recapitulatif {
            Some(Recapitulatif::Lu(r)) if r.etat != EtatDEcran::Fait => e.push(Encart::de(r.etat, "", r.phrase.clone())),
            Some(Recapitulatif::Illisible { titre, erreur }) => e.push(Encart::de(EtatDEcran::AFaire, *titre, erreur.clone())),
            Some(Recapitulatif::Lu(_)) | None => {}
        }
        if self.deja_depose.is_some() {
            if !self.a_jour {
                e.push(Encart::de(EtatDEcran::AFaire, "", "Les paies du mois ont changé depuis son dépôt."));
            }
            return e;
        }
        if !self.a_jour {
            e.push(Encart::de(EtatDEcran::AFaire, "", "Les paies du mois ont changé depuis que ce fichier est écrit : rouvrez cette fenêtre pour le refaire."));
        }
        // Un fichier qui remplace la DSN partie porte son ordre (`remplacement_du_fichier`).
        if let (Some(r), Some(ordre)) = (self.remplacement.as_ref().filter(|r| r.fichier_remplace), &self.ordre) {
            let partie: String = r.etat.dernier_ordre.iter().map(|o| format!(" (ordre {})", o)).collect();
            e.push(Encart::de(
                EtatDEcran::AFaire,
                format!("Annule-et-remplace intégral — ordre {}", ordre),
                format!(
                    "Il remplace la DSN réelle déjà partie pour ce mois{}, ordres de télépaiement compris : c'est lui qui vaudra. Admis jusqu'au {} à minuit.",
                    partie,
                    r.etat.limite.jj_mm_aaaa()
                ),
            ));
        } else if let Some(remplace) = &self.remplace {
            e.push(Encart::de(EtatDEcran::Information, "", format!("Ce fichier remplace la déclaration {}.", remplace)));
        }
        // Sans taux transmis par la DGFiP, la grille de l'article 204 H du CGI s'applique (le depot n'est pas bloque) ; un
        // taux transmis arrive par les retours, qu'on releve.
        if self.pas_bareme > 0 {
            let n = self.pas_bareme;
            e.push(Encart::de(
                EtatDEcran::AFaire,
                format!("Prélèvement à la source : {} versement{} sur {} sans taux transmis", n, if n > 1 { "s" } else { "" }, self.pas_versements),
                "Relever les retours avant de déposer ; sinon, la grille par défaut s'applique.",
            ));
        }
        e.extend(avertissements.iter().map(|a| a.en_encart(EtatDEcran::AFaire)));
        e.extend(crate::depots::encart_du_test_refuse(&self.repetition));
        if self.mode != Some(Mode::Reel) {
            e.push(Encart::de(EtatDEcran::Information, crate::depots::ENVOI_DE_TEST.0, crate::depots::ENVOI_DE_TEST.1));
        }
        e
    }

    /// CE QU'ELLE EST, en mots (un signalement, sa nature et le jour de son evenement) : ses salaries, et ses
    /// contrats quand le recapitulatif se lit (« 2 salariés, 4 contrats »).
    fn ce_qu_elle_est(&self) -> String {
        let quoi = match (self.signalement, self.evenement) {
            (true, Some(j)) => Some(format!("{} du {}", self.libelle_nature, j.jj_mm_aaaa())),
            _ => None,
        };
        let mut l: Vec<String> = quoi.into_iter().collect();
        l.push(socle::ecran::compte(self.salaries, "salarié", "salariés"));
        if let Some(Recapitulatif::Lu(r)) = &self.recapitulatif {
            l.push(socle::ecran::compte(r.n_contrats, "contrat", "contrats"));
            if r.n_corrections > 0 {
                l.push(socle::ecran::compte(r.n_corrections, "correction d'un mois déjà déclaré", "corrections d'un mois déjà déclaré"));
            }
        }
        l.join(", ")
    }

}

/// `apercu_depot_dsn` : ce qui partirait, en clair, sans rien envoyer ni demander. `fichier` est deja resolu
/// (`depots::designee`). Son en-tete (nature, mois, evenement, type, ordre, constitution, etablissement) est ce que le
/// moteur y a mis, lu comme au depot (`depot_acte::trace_a_deposer`) ; le fichier lu (`dsn_lue`) ne dit que son contenu :
/// le mode qu'il code, l'emetteur, la fraction, les salaries, les versements, le recapitulatif.
pub(crate) fn apercu_depot_dsn(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, fichier: &std::path::Path) -> R<ApercuDsn> {
    let chemin = fichier.to_path_buf();
    let trace = crate::gestes::depot_acte::trace_a_deposer(ctx, &chemin)?;
    let contenu = lire_octets(&chemin)?;
    let a = declarations::dsn_lue::lire(&contenu, None)?;
    let mut m = Moteur::nouveau(ctx, compagnie);
    let lignes = m.lignes()?;
    let empreinte = socle::fichiers::Empreinte::des_octets(&contenu).courte();
    let deja = etats::deja_depose(&lignes, documents::Acte::Dsn, &empreinte);
    let nom = NomDeFichier::du(std::path::Path::new(&chemin))?;
    let signalement = trace.est_signalement();
    let mois = trace.mois();
    let nic = Some(&trace.etablissement);
    let remplacement = if signalement { None } else { Some(remplacement_du_fichier(&mut m, &trace)?) };
    let recapitulatif = if signalement {
        None
    } else {
        Some(match recapitulatif_dsn(ctx, compagnie, &a, mois, nic) {
            Ok(v) => Recapitulatif::Lu(v),
            Err(e) => Recapitulatif::Illisible { titre: "Récapitulatif illisible", erreur: e.phrase },
        })
    };
    let repetition = etats::repetition(&lignes, documents::Acte::Dsn, &empreinte, &nom);
    // Un signalement ne se refait pas depuis les paies.
    let a_jour = signalement || crate::gestes::depart::refabriquer(ctx, compagnie, std::path::Path::new(&chemin), mois, nic)?.is_some();
    Ok(ApercuDsn {
        fichier: std::path::PathBuf::from(&chemin),
        nom: nom.into(),
        mois,
        mode: a.nature_envoi,
        signalement,
        nature_declaration: trace.nature,
        libelle_nature: trace.nature.libelle().to_string(),
        evenement: trace.evenement(),
        type_declaration: Some(trace.type_declaration),
        libelle_type: Some(trace.type_declaration.libelle()),
        ordre: Some(trace.ordre),
        fraction: a.fraction,
        remplace: a.remplace,
        constitution: Some(trace.constitution.jj_mm_aaaa()),
        siren: a.emetteur.clone(),
        salaries: a.individus.len(),
        lignes: a.lignes,
        pas_versements: a.pas_versements(),
        pas_bareme: a.pas_bareme(),
        a_jour,
        deja_depose: deja,
        remplacement,
        recapitulatif,
        repetition,
    })
}
