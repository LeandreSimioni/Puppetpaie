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
use declarations::dsn_lue::{ContratDeclare, DsnLue, Mesures, VersementLu};
use documents::ecrire_documents::paies_aux_numeros_declares;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use droit::natures::{Fraction, IdentifiantDeDeclaration, NumeroDOrdre, TypeDActivite};
use engagement::calcul::Paie;
use envois::etats;
use socle::date::{Jour, PeriodeOuverte};
use socle::echec::{refus, Echec, R};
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
    paies_aux_numeros_declares(ctx, compagnie, mois, None, &departs).map(|t| t.1)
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
        let numero = c.numero.clone().ok_or_else(|| refus("Un contrat du fichier ne porte pas son numéro (S21.G00.40.009)."))?;
        Ok(MesuresDuContrat { mois: d.mesures(c.individu, &numero, false), rappel: d.mesures(c.individu, &numero, true), contrat: c, numero })
    }
}

/// Un versement du fichier (S21.G00.50.001, .004, .002, .006, .009), tel qu'il l'ecrit ; ce qu'il ne dit pas est vide.
#[derive(Debug, Serialize)]
struct VersementDuFichier {
    date: Option<Jour>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_verse: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_fiscal: Option<Montant>,
    taux_pas: Option<droit::pas::TauxDePas>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    montant_pas: Option<Montant>,
}

impl VersementDuFichier {
    fn de(v: &VersementLu) -> VersementDuFichier {
        VersementDuFichier { date: v.verse_le, net_verse: v.nets.net_verse, net_fiscal: v.nets.net_imposable, taux_pas: v.nets.taux_pas, montant_pas: v.nets.pas }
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
    let mut salaries = Vec::new();
    let (mut n_contrats, mut n_ecarts, mut n_corrections) = (0usize, 0usize, 0usize);
    for (individu, sal) in d.individus.iter().enumerate() {
        let lus = d.contrats_de(individu).map(|c| MesuresDuContrat::de(d, c)).collect::<R<Vec<MesuresDuContrat>>>()?;
        let mut contrats = Vec::new();
        // Un contrat se dit par ce qu'il declare pour le mois, comparé a la paie du mois, et par ses rappels d'un mois deja
        // declare (`dsn_lue::Remuneration::rappel`), qui ne se comparent pas a la paie du mois. Un contrat qui n'a que des rappels
        // n'a pas de ligne du mois.
        for (c, correction) in lus.iter().flat_map(|c| [(c, false), (c, true)]) {
            let m = if correction { &c.rappel } else { &c.mois };
            if (correction || c.rappel.remunere) && !m.remunere {
                continue;
            }
            let cle = (sal.code_salarie.clone(), c.numero.clone());
            let p = par_numero.get(&cle).map(|&i| &liste[i]);
            vus.insert(cle);
            let mut ecarts: Vec<String> = Vec::new();
            match p {
                _ if correction => {}
                None => {
                    if compare {
                        ecarts.push("aucune paie du mois ne porte ce contrat".to_string());
                    }
                }
                Some(p) => ecarts.extend(ecarts_a_la_paie(p, m, c.contrat)?),
            }
            if correction {
                n_corrections += 1;
            } else {
                n_contrats += 1;
            }
            if !ecarts.is_empty() {
                n_ecarts += 1;
            }
            let declare = c.contrat;
            // Sous la colonne « Fin », la date seule : le nom de la colonne ne se redit pas.
            let fin_dit = match (correction, declare.fin_declaree) {
                (true, _) => "mois déjà déclaré".to_string(),
                (false, Some(j)) => j.jj_mm_aaaa(),
                (false, None) => "en cours".to_string(),
            };
            contrats.push(ContratDuFichier {
                activite_dit: activite_dite(m, correction),
                dates_dit: dates_dites(&declare.periode),
                fin_dit,
                numero: c.numero.clone(),
                contrat: declare.periode,
                emploi: declare.emploi.emploi.clone(),
                nature_dsn: declare.nature_dsn.clone(),
                objet: declare.objet.clone(),
                brut: m.brut.map(Montant::au_centime),
                jours: m.jours,
                cachets: m.cachets,
                heures: m.heures,
                fin_declaree: declare.fin_declaree,
                motif_fin: declare.motif_fin,
                remunere: m.remunere,
                paie: p.is_some(),
                correction,
                // Un contrat du fichier qui ne dit pas ce que dit la paie : a corriger, la compagnie le peut.
                pastille_ecarts: (!ecarts.is_empty()).then(|| Pastille::de(socle::ecran::EtatDEcran::AFaire, &ecarts.join(" ; "))),
                ecarts,
            });
        }
        let versements = d.versements_de(individu).map(VersementDuFichier::de).collect();
        salaries.push(SalarieDuFichier { identite: sal.identite.clone(), contrats, versements });
    }
    let mut absents = Vec::new();
    for cle in &ordre {
        if vus.contains(cle) {
            continue;
        }
        let p = &liste[par_numero[cle]];
        let n = &cle.1;
        let nom = p.salarie.nomme().map(|n| n.dit().to_string());
        let dit = match &nom {
            Some(x) => format!("{} — contrat {}, du {}", x, n, p.engagement.contrat().debut().jj_mm_aaaa()),
            None => format!("Contrat {}, du {}", n, p.engagement.contrat().debut().jj_mm_aaaa()),
        };
        absents.push(AbsentDuFichier {
            salarie: p.salarie.id.clone(),
            dit,
            nom,
            numero: n.clone(),
            contrat: p.engagement.contrat(),
            pastille: Pastille::de(socle::ecran::EtatDEcran::AFaire, "absent du fichier"),
        });
    }
    let conforme = compare && absents.is_empty() && n_ecarts == 0;
    let s = |n: usize| if n > 1 { "s" } else { "" };
    let phrase = if conforme {
        "Tous les contrats de la paie sont dans la DSN, tels que la paie les dit.".to_string()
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
        format!("Le fichier ne se compare pas à la paie du mois : {}", m.phrase.dite_ici())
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
    Ok(RecapDsn {
        colonnes: vec![
            socle::ecran::ColonneRendue::de_texte("Salarié"),
            socle::ecran::ColonneRendue::de_texte("Contrat"),
            socle::ecran::ColonneRendue::de_texte("Dates"),
            socle::ecran::ColonneRendue::de_texte("Emploi"),
            socle::ecran::ColonneRendue::de_nombres("Activité"),
            socle::ecran::ColonneRendue::de_nombres("Brut"),
            socle::ecran::ColonneRendue::de_texte("Fin"),
        ],
        salaries,
        absents,
        n_contrats,
        n_corrections,
        phrase,
        compare,
        conforme,
        etat,
    })
}

// ------------------------------------------------------------------ l'apercu

/// CE QUE LA DSN DECLARE, CONTRAT PAR CONTRAT, compare aux contrats saisis (`recapitulatif_dsn`) : ses salaries, les
/// contrats de la paie absents du fichier, combien de contrats du mois et de corrections d'un mois deja declare il porte,
/// la phrase de la comparaison et son etat.
#[derive(Debug, Serialize)]
pub(crate) struct RecapDsn {
    /// Les colonnes de son tableau, un contrat par rangee.
    colonnes: Vec<socle::ecran::ColonneRendue>,
    salaries: Vec<SalarieDuFichier>,
    absents: Vec<AbsentDuFichier>,
    n_contrats: usize,
    n_corrections: usize,
    pub(crate) phrase: String,
    compare: bool,
    conforme: bool,
    /// L'etat de la comparaison, d'ou son encart tire sa couleur (`ApercuDsn::encart_d_etat`).
    #[serde(skip)]
    etat: socle::ecran::EtatDEcran,
}

/// Le recapitulatif, ou pourquoi il ne se lit pas.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum Recapitulatif {
    Lu(RecapDsn),
    Illisible { titre: &'static str, erreur: String },
}

/// Un salarie du fichier : son identite, ses contrats, ses versements.
#[derive(Debug, Serialize)]
struct SalarieDuFichier {
    #[serde(flatten)]
    identite: declarations::identite::IdentiteDeclaree,
    contrats: Vec<ContratDuFichier>,
    versements: Vec<VersementDuFichier>,
}

/// Un contrat du fichier, ce qu'il declare pour le mois (ou en correction d'un mois deja declare), en clair, et ses
/// ecarts a la paie. Ce que le fichier ne dit pas est vide.
#[derive(Debug, Serialize)]
struct ContratDuFichier {
    activite_dit: String,
    dates_dit: String,
    fin_dit: String,
    numero: engagement::numeros::NumeroContrat,
    contrat: PeriodeOuverte,
    emploi: Option<String>,
    /// La nature du contrat telle que la DSN la code (S21.G00.40.007).
    #[serde(rename = "nature")]
    nature_dsn: Option<String>,
    objet: Option<droit::fiche::NumeroObjetSpectacle>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    brut: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::sans_zero::serialize")]
    jours: Jours,
    #[serde(serialize_with = "socle::grandeurs::ecrit::sans_zero::serialize")]
    cachets: Cachets,
    #[serde(serialize_with = "socle::grandeurs::ecrit::sans_zero::serialize")]
    heures: Heures,
    fin_declaree: Option<Jour>,
    motif_fin: Option<droit::natures::MotifDeRupture>,
    remunere: bool,
    paie: bool,
    correction: bool,
    pastille_ecarts: Option<Pastille>,
    ecarts: Vec<String>,
}

/// Un contrat de la paie du mois que le fichier ne porte pas.
#[derive(Debug, Serialize)]
struct AbsentDuFichier {
    salarie: droit::contexte::IdSalarie,
    nom: Option<String>,
    numero: engagement::numeros::NumeroContrat,
    contrat: PeriodeOuverte,
    dit: String,
    pastille: Pastille,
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
fn remplacement_du_fichier(m: &mut Moteur, trace: &TraceDeLaDsn, rien_n_attend: droit::contexte::RienNAttend) -> R<RemplacementDuFichier> {
    let r = m.etat_remplacement(trace.mois(), Some(&trace.etablissement), rien_n_attend)?;
    // Une declaration qui ne remplace pas, ou rien de depose : le fichier ne remplace rien.
    let remplace = trace.type_declaration.remplace() && r.deposee && r.dernier_ordre.is_none_or(|d| trace.ordre > d);
    Ok(RemplacementDuFichier { etat: r, fichier_remplace: remplace })
}

/// CE QUE LE FICHIER DSN DECLARE, en clair (`apercu_depot_dsn`) : son en-tete (ce qu'il ne dit pas est vide), ce qu'il
/// declare, ses ordres de telepaiement, s'il est deja depose (`deja_depose` : la ligne du journal), l'annule-et-remplace,
/// le recapitulatif et le test.
#[derive(Debug, Serialize)]
pub(crate) struct ApercuDsn {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub(crate) fichier: std::path::PathBuf,
    pub(crate) nom: String,
    /// Ce qui se montre (l'encart de son etat, les ordres, le recapitulatif) est dans l'ecran de la boite
    /// (`ce_qu_elle_declare`).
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
    /// SES ORDRES DE TELEPAIEMENT EN CLAIR, ceux de la DSN fabriquee depuis les paies qu'elle couvre ; aucun : le fichier
    /// ne dit plus ce que disent les paies du mois, et ses ordres ne se montrent pas.
    #[serde(skip)]
    pub(crate) ordres: Option<Vec<declarations::ordres_paiement::OrdreEnClair>>,
    pub(crate) deja_depose: Option<envois::ligne::Ligne>,
    pub(crate) remplacement: Option<RemplacementDuFichier>,
    #[serde(skip)]
    pub(crate) recapitulatif: Option<Recapitulatif>,
    pub(crate) repetition: etats::Repetition,
}

/// Ce qu'une DSN declare, tel que la boite du depot le montre : ses encarts, ses tableaux, et les contrats de la paie
/// absents du fichier, chacun un rang.
pub(crate) struct CeQuElleDeclare<C, V, X> {
    pub(crate) encarts: Vec<crate::Encart>,
    pub(crate) tableaux: Vec<socle::ecran::TableauRendu>,
    pub(crate) rangs: Vec<crate::ecran::RangDeLEcran<C, V, X>>,
}

/// Une chose que les encarts de l'etat disent (`ApercuDsn::encart_d_etat`) : son etat, son titre (vide : elle n'en a pas), et
/// sa phrase ; chacune a son encart.
struct CeQueDitLEtat {
    etat: socle::ecran::EtatDEcran,
    titre: String,
    phrase: String,
    /// Les textes qu'elle cite (un avertissement de l'ecriture) ; aucun : rien a lire.
    lire: Vec<droit::source::TexteALire>,
}

impl CeQueDitLEtat {
    fn de(etat: socle::ecran::EtatDEcran, phrase: impl Into<String>) -> CeQueDitLEtat {
        CeQueDitLEtat { etat, titre: String::new(), phrase: phrase.into(), lire: Vec::new() }
    }

    /// Une chose qui a un titre.
    fn titree(etat: socle::ecran::EtatDEcran, titre: impl Into<String>, phrase: impl Into<String>) -> CeQueDitLEtat {
        CeQueDitLEtat { titre: titre.into(), ..CeQueDitLEtat::de(etat, phrase) }
    }

    /// Son encart : sa couleur, son titre et sa phrase.
    fn en_encart(self) -> crate::Encart {
        crate::Encart::de(self.etat, self.titre, self.phrase).lisant(self.lire)
    }
}

/// L'ENCART DU FICHIER DEJA DEPOSE (`deja`, sa ligne du journal) : redeposer le meme fichier ne remplace rien.
pub(crate) fn deja_depose_dit(deja: &envois::ligne::Ligne) -> (&'static str, String) {
    (
        "Ce fichier a déjà été déposé",
        format!(
            "Le {}, en mode {}. Redéposer le même fichier ne remplace rien : un annule-et-remplace se produit, il ne se redépose pas.",
            deja.quand().dit(),
            match deja.mode() {
                Mode::Reel => "réel",
                Mode::Test => "test",
            }
        ),
    )
}

impl ApercuDsn {
    /// LES ENCARTS DE SON ETAT, en tete de la boite. Chaque chose vraie a son encart, sa couleur, son titre s'il en a un
    /// et sa phrase, dans l'ordre : ce que le fichier dit compare a la paie, un fichier qui ne dit plus ce que disent les
    /// paies, le remplacement qu'il porte, le prelevement a la source sur la grille par defaut, le fichier deja depose,
    /// chaque avertissement de son ecriture (`avertissements`, avec les textes qu'il cite), ou en est son test, et ce qui
    /// ferme le reel (un fichier code envoi de test, `self.mode` ; la raison que les depots ouverts donnent,
    /// `reel_ferme`) : jointes en une phrase, elles passeraient la place de la route. La tete vient en premier : le
    /// premier refus, sinon la premiere chose a faire, sinon le test. Elle seule porte le titre de l'etat de la DSN, ce
    /// qu'elle est (le mois, ses salaries, ses contrats), et sa couleur le dit : vert, pret a envoyer (le test de ce
    /// contenu revenu conforme, le reel ouvert, et rien a faire) ; orange, quelque chose a faire ; rouge, bloque (le test
    /// refuse) ; sans couleur, rien a faire et pas encore pret (un test qui attend son compte rendu, un fichier code envoi
    /// de test).
    pub(crate) fn encart_d_etat(&self, avertissements: &[crate::mois::AvisVu], reel_ferme: Option<&socle::texte::Phrase>) -> Vec<crate::Encart> {
        use socle::ecran::EtatDEcran;
        let mut dit: Vec<CeQueDitLEtat> = Vec::new();
        match &self.recapitulatif {
            Some(Recapitulatif::Lu(r)) => dit.push(CeQueDitLEtat::de(r.etat, r.phrase.clone())),
            Some(Recapitulatif::Illisible { titre, erreur }) => dit.push(CeQueDitLEtat::titree(EtatDEcran::AFaire, *titre, erreur)),
            None => {}
        }
        if self.ordres.is_none() {
            dit.push(CeQueDitLEtat::de(EtatDEcran::AFaire, "Ce fichier ne dit plus ce que disent les paies du mois : le refaire (Produire la DSN) avant de le déposer."));
        }
        if let Some(remplace) = &self.remplace {
            dit.push(CeQueDitLEtat::de(EtatDEcran::Information, format!("Ce fichier remplace la déclaration {}.", remplace)));
        }
        // Un fichier qui remplace la DSN partie porte son ordre (`remplacement_du_fichier`).
        if let (Some(r), Some(ordre)) = (self.remplacement.as_ref().filter(|r| r.fichier_remplace), &self.ordre) {
            let partie: String = r.etat.dernier_ordre.iter().map(|o| format!(" (ordre {})", o)).collect();
            dit.push(CeQueDitLEtat::titree(
                EtatDEcran::AFaire,
                &format!("Annule-et-remplace intégral — ordre {}", ordre),
                &format!(
                    "Il remplace la DSN réelle déjà partie pour ce mois{}, ordres de télépaiement compris : c'est lui qui vaudra. Admis jusqu'au {} à minuit.",
                    partie,
                    r.etat.limite.jj_mm_aaaa()
                ),
            ));
        }
        // Sans taux transmis par la DGFiP, la grille de l'article 204 H du CGI s'applique (le depot n'est pas bloque) ; un
        // taux transmis arrive par les retours, qu'on releve.
        if self.pas_bareme > 0 {
            let n = self.pas_bareme;
            dit.push(CeQueDitLEtat::titree(
                EtatDEcran::AFaire,
                &format!("Prélèvement à la source : {} versement{} sur {} sans taux transmis", n, if n > 1 { "s" } else { "" }, self.pas_versements),
                "Relever les retours avant de déposer ; sinon, la grille par défaut s'applique.",
            ));
        }
        if let Some(deja) = &self.deja_depose {
            let (titre, phrase) = deja_depose_dit(deja);
            dit.push(CeQueDitLEtat::titree(EtatDEcran::AFaire, titre, &phrase));
        }
        for a in avertissements {
            let e = a.en_encart(EtatDEcran::AFaire);
            dit.push(CeQueDitLEtat { lire: e.lire, ..CeQueDitLEtat::de(EtatDEcran::AFaire, e.phrase) });
        }
        // Ou en est le test (`etats::repetition`) : conforme, fait ; en test, on attend ; refuse, bloque ; un test qui
        // n'a pas abouti se refait, a faire comme un test jamais fait.
        let test = match self.repetition.etat {
            etats::EtatDuTest::Testee => EtatDEcran::Fait,
            etats::EtatDuTest::EnTest => EtatDEcran::Information,
            etats::EtatDuTest::TestRefuse => EtatDEcran::Refuse,
            etats::EtatDuTest::TestInabouti | etats::EtatDuTest::Ecrite => EtatDEcran::AFaire,
        };
        // Refuse ou inabouti, le test a son titre ; autrement, le titre de l'etat le dit deja.
        let titre_du_test = match self.repetition.etat {
            etats::EtatDuTest::TestRefuse | etats::EtatDuTest::TestInabouti => self.repetition.titre.clone(),
            etats::EtatDuTest::Testee | etats::EtatDuTest::EnTest | etats::EtatDuTest::Ecrite => String::new(),
        };
        let du_test = dit.len();
        dit.push(CeQueDitLEtat::titree(test, titre_du_test, self.repetition.phrase.to_string()));
        // Ce qui ferme le reel : un fichier code envoi de test ne part qu'en test ; sinon, la raison des depots ouverts.
        let reel_ouvert = self.mode == Some(Mode::Reel) && reel_ferme.is_none();
        if self.mode != Some(Mode::Reel) {
            dit.push(CeQueDitLEtat::titree(EtatDEcran::Information, crate::depots::ENVOI_DE_TEST.0, crate::depots::ENVOI_DE_TEST.1));
        }
        dit.extend(reel_ferme.map(|p| CeQueDitLEtat::de(EtatDEcran::Information, p.to_string())));
        // LA TETE : le premier refus, sinon la premiere chose a faire, sinon le test, toujours dit. Sa couleur est l'etat
        // de la DSN : celle de la chose, sauf un test conforme quand le reel est ferme, qui n'est pas pret a envoyer.
        let tete = match dit.iter().position(|d| d.etat == EtatDEcran::Refuse) {
            Some(i) => i,
            None => match dit.iter().position(|d| d.etat == EtatDEcran::AFaire) {
                Some(i) => i,
                None => du_test,
            },
        };
        let etat = match dit[tete].etat {
            EtatDEcran::Fait if !reel_ouvert => EtatDEcran::Information,
            e => e,
        };
        let devant = match etat {
            EtatDEcran::Fait => "Prêt à envoyer : ",
            EtatDEcran::AFaire => "À faire avant l'envoi : ",
            EtatDEcran::Refuse => "Bloqué : ",
            _ => "",
        };
        // Seule la tete porte le titre de l'etat, en premier ; le sien, si elle en a un, le suit. Les autres gardent leur
        // couleur et leur titre, a la suite, dans l'ordre.
        let d = dit.remove(tete);
        let ce_qu_elle_est = format!("{}{}", devant, self.ce_qu_elle_est());
        let titre = if d.titre.is_empty() { ce_qu_elle_est } else { format!("{} — {}", ce_qu_elle_est, d.titre) };
        std::iter::once(CeQueDitLEtat { etat, titre, ..d }).chain(dit).map(CeQueDitLEtat::en_encart).collect()
    }

    /// CE QU'ELLE EST, en mots : son mois (un signalement, sa nature et le jour de son evenement), ses salaries, et ses
    /// contrats quand le recapitulatif se lit (« décembre 2026, 2 salariés, 4 contrats »).
    fn ce_qu_elle_est(&self) -> String {
        let quoi = match (self.signalement, self.evenement) {
            (true, Some(j)) => format!("{} du {}", self.libelle_nature, j.jj_mm_aaaa()),
            _ => self.mois.libelle(socle::mois::Graphie::Accentuee),
        };
        let mut l = vec![quoi, socle::ecran::compte(self.salaries, "salarié", "salariés")];
        if let Some(Recapitulatif::Lu(r)) = &self.recapitulatif {
            l.push(socle::ecran::compte(r.n_contrats, "contrat", "contrats"));
            if r.n_corrections > 0 {
                l.push(socle::ecran::compte(r.n_corrections, "correction d'un mois déjà déclaré", "corrections d'un mois déjà déclaré"));
            }
        }
        l.join(", ")
    }

    /// CE QU'ELLE DECLARE, A L'ECRAN : les encarts de son etat `etat` (`encart_d_etat`), en tete ; le recapitulatif, contrat par contrat (un
    /// nombre a la francaise, une correction signee d'un vrai moins : « −184 h » s'ajoute a ce qui a deja ete declare ; les
    /// ecarts d'un contrat a la paie, sous lui), et chaque contrat de la paie absent du fichier ; puis les prelevements :
    /// chaque ordre de telepaiement, son organisme (ce qu'il paie dans son « i »), son montant, la date du prelevement (ce
    /// qui la fixe dans son « i »), son credit sous lui, et leur total.
    pub(crate) fn ce_qu_elle_declare<C, V, X>(&self, etat: Vec<crate::Encart>) -> CeQuElleDeclare<C, V, X> {
        use socle::ecran::{ColonneRendue, EtatDEcran, RangeeRendue, SorteDeRangee, TableauRendu};
        let signe = |s: String| match s.strip_prefix('-') {
            Some(r) => format!("−{}", r),
            None => s,
        };
        let mut encarts = etat;
        let (mut tableaux, mut rangs) = (Vec::new(), Vec::new());
        if let Some(Recapitulatif::Lu(r)) = &self.recapitulatif {
            let vides = r.colonnes.len().saturating_sub(2);
            let mut rangees = Vec::new();
            for s in &r.salaries {
                let nom = [s.identite.nom.as_deref(), s.identite.prenoms.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
                for (i, c) in s.contrats.iter().enumerate() {
                    let brut = match (c.remunere, c.brut) {
                        (true, Some(b)) => signe(socle::texte::euros(b)),
                        _ => "—".to_string(),
                    };
                    let cellules = vec![(i == 0).then(|| nom.clone()), Some(c.numero.to_string()), Some(c.dates_dit.clone()), c.emploi.clone(), Some(c.activite_dit.clone()), Some(brut), Some(c.fin_dit.clone())];
                    rangees.push(RangeeRendue::de(SorteDeRangee::Ligne, cellules));
                    if let Some(p) = c.pastille_ecarts.as_ref().filter(|_| !c.ecarts.is_empty()) {
                        let dit = format!("{} : {}", p.mots, c.ecarts.join(" ; "));
                        rangees.push(RangeeRendue::de(SorteDeRangee::Detail, std::iter::once(None).chain(std::iter::once(Some(dit))).chain(std::iter::repeat_n(None, vides)).collect()).en_etat(p));
                    }
                }
            }
            tableaux.push(TableauRendu { titre: Some("Contrats"), ..TableauRendu::de(r.colonnes.clone(), rangees) });
            rangs.extend(r.absents.iter().map(|a| crate::ecran::RangDeLEcran { pastille: Some(a.pastille.clone()), ..crate::ecran::RangDeLEcran::dit(a.dit.clone(), Vec::new()) }));
        }
        match &self.ordres {
            Some(ordres) if !ordres.is_empty() => {
                let mut rangees = Vec::new();
                for o in ordres {
                    // Une regularisation d'un mois deja declare se dit a cote de l'organisme (`OrdreEnClair::regularisation`).
                    let organisme = if o.regularisation { format!("{} (régularisation)", o.organisme) } else { o.organisme.clone() };
                    rangees.push(
                        RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(organisme), Some(socle::texte::euros(o.montant)), Some(o.quand_dit.clone())])
                            .avec_le_i(0, o.objet.clone())
                            .avec_le_i(2, o.source.to_string()),
                    );
                    if let Some(c) = &o.credit {
                        rangees.push(RangeeRendue::de(SorteDeRangee::Detail, vec![Some(format!("{} {}", c.titre, c.que_faire)), None, None]));
                    }
                }
                let total = ordres.iter().fold(Montant::ZERO, |t, o| t + o.montant);
                rangees.push(RangeeRendue::de(SorteDeRangee::TotalGeneral, vec![Some("Total".to_string()), Some(socle::texte::euros(total)), None]));
                let colonnes = vec![ColonneRendue::de_texte("Organisme"), ColonneRendue::de_nombres("Montant"), ColonneRendue::de_texte("Prélèvement")];
                tableaux.push(TableauRendu { titre: Some("Prélèvements"), ..TableauRendu::de(colonnes, rangees) });
            }
            // Aucun ordre : rien a faire, aucune couleur. Un fichier qui ne dit plus ce que disent les paies, l'encart de
            // l'etat le dit.
            Some(_) => encarts.push(crate::Encart::de(EtatDEcran::Information, "", "Aucun ordre de télépaiement dans ce fichier.")),
            None => {}
        }
        CeQuElleDeclare { encarts, tableaux, rangs }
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
    let remplacement = if signalement { None } else { Some(remplacement_du_fichier(&mut m, &trace, crate::redire::preuve(ctx)?)?) };
    let recapitulatif = if signalement {
        None
    } else {
        Some(match recapitulatif_dsn(ctx, compagnie, &a, mois, nic) {
            Ok(v) => Recapitulatif::Lu(v),
            Err(e) => Recapitulatif::Illisible { titre: "Récapitulatif illisible", erreur: e.phrase.dite() },
        })
    };
    let repetition = etats::repetition(&lignes, documents::Acte::Dsn, &empreinte, &nom);
    // LES ORDRES DE PAIEMENT EN CLAIR : a qui, pour quoi, combien, pour quand -- ceux de la DSN fabriquee
    // depuis les paies qu'elle couvre (`depart::refabriquer`) ; un fichier qui ne dit plus ce que disent les paies n'en
    // montre aucun. Un signalement n'en porte pas.
    let ordres = if signalement {
        Some(Vec::new())
    } else {
        crate::gestes::depart::refabriquer(ctx, compagnie, std::path::Path::new(&chemin), mois, nic, crate::redire::preuve(ctx)?)?
            .map(|f| -> R<_> { declarations::ordres_paiement::decrire(&f.ordres, mois, ctx.echeance_dsn()?) })
            .transpose()?
    };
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
        ordres,
        deja_depose: deja,
        remplacement,
        recapitulatif,
        repetition,
    })
}

/// Un nombre du fichier, a la francaise ; une correction le signe d'un vrai moins (« −184 » : ce qui s'ajoute a ce qui a
/// deja ete declare).
fn nombre_dit<G: socle::grandeurs::Grandeur>(g: G) -> String {
    socle::texte::virgule(g).replacen('-', "−", 1)
}

/// L'ACTIVITE D'UN CONTRAT EN UNE COLONNE : « 4 cachets · 4 j », « 151,67 h » ; « correction : » devant celle d'un mois
/// deja declare ; « — » sans rien.
fn activite_dite(m: &Mesures, correction: bool) -> String {
    let mut l = Vec::new();
    if !m.cachets.est_nul() {
        l.push(format!("{} {}", nombre_dit(m.cachets), if m.cachets.abs() > Cachets::UN { "cachets" } else { "cachet" }));
    }
    if !m.heures.est_nul() {
        l.push(format!("{} h", nombre_dit(m.heures)));
    }
    if !m.jours.est_nul() {
        l.push(format!("{} j", nombre_dit(m.jours)));
    }
    let a = if l.is_empty() { "—".to_string() } else { l.join(" · ") };
    if correction { format!("correction : {}", a) } else { a }
}

/// Les dates d'un contrat sur une ligne : « 06/10 → 09/10/2026 » dans une meme annee, le jour seul s'il n'en a qu'un.
fn dates_dites(periode: &PeriodeOuverte) -> String {
    let debut = periode.debut();
    match periode.fin() {
        Some(f) if f != debut => {
            let d = debut.jj_mm_aaaa();
            let d = if debut.iso().get(..4) == f.iso().get(..4) { d.chars().take(5).collect() } else { d };
            format!("{} → {}", d, f.jj_mm_aaaa())
        }
        _ => debut.jj_mm_aaaa(),
    }
}
