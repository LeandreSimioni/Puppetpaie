//! Ce que la page ecrit pour l'exercice : `cloture` (et sa
//! reouverture, `rouvrir`) et `export-compta`.
//!
//! - L'export compta : les ecritures de l'annee (ou de `du` a `au`), mois par mois, et leur CSV
//!   (`documents::ecritures_comptables`).
//! - La cloture : fige l'annee (`config/exercices.json`) et reunit ce qu'il faut garder en un zip
//!   (`sorties/exercices/Exercice_AAAA.zip`) : saisies, sorties, retours des organismes, journal des depots,
//!   fiches, bareme, export compta, LISEZ-MOI ; les sorties des mois de l'annee n'y sont plus qu'une fois, dans le zip
//!   (`documents::sorties_du_mois::SortiesDuMois` les y lit). Le zip est ecrit par le zip de `routes::dossier_salarie` (deflate,
//!   CRC-32, entrees dans un ordre fixe) : la liste des fichiers et chacun d'eux sont fixes, octet pour octet ; les
//!   octets COMPRESSES (donc l'empreinte et la taille de l'archive) dependent du compresseur, et l'empreinte rendue
//!   est celle de l'archive que ce programme a reellement ecrite.
//!
//! Un refus de l'export pendant la cloture (un refus metier, `Refuse`, dont les refus du calcul) n'arrete pas la
//! cloture : il est rendu dans `manques`, et l'archive part sans export.

use std::collections::BTreeMap;
use socle::echec::Classe;
use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::contexte::Contexte;
use socle::echec::erreur;
use socle::fichiers::{CheminRelatif, Empreinte, NomDeFichier};
use socle::mois::{Annee, Mois};
use socle::grandeurs::{Montant, Octets};
use socle::paris::Moment;
use socle::echec::{Echec, R};
use crate::dossier_salarie::{entree_ecrite, entree_fichier, entree_tel_quel, zip, Entree};
use documents::ecritures_comptables::{csv_compta, ecritures_du_mois, Ecriture};
use documents::plan_comptable::plan_comptable;
use crate::rappels::mois_de_l_annee;
use crate::declaration::{charge, dit};
use crate::historique::ANNEE;
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};

#[track_caller]
fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}

#[track_caller]
fn en_os(e: &std::io::Error, p: &Path) -> Echec {
    socle::echec::du_disque(p, e).reclasser(Classe::Disque)
}

/// Une erreur d'operation, que l'appelant rattrape : celles que le moteur nomme, et
/// les refus du calcul (sans classe, `SaisieIncomplete`, une case qui manque), qui en sont.
fn est_une_erreur_d_operation(e: &Echec) -> bool {
    matches!(e.classe, None | Some(Classe::Refuse | Classe::SaisieIncomplete | Classe::Manque | Classe::CaseExigee))
}

/// L'heure de Paris, a la seconde.
fn maintenant() -> Moment {
    socle::temps::secondes().a_la_seconde()
}


// ------------------------------------------------------------------ le journal des depots

/// Une DSN est-elle partie pour ce mois, et pas refusee au bilan ? (`compagnie::etat_dsn`)
fn dsn_acceptee(ctx: &Contexte, mois: Mois) -> R<bool> {
    Ok(compagnie::etat_dsn::du_mois(ctx, mois, None)?.partie())
}

// ------------------------------------------------------------------ l'export compta

/// L'export compta d'un exercice.
pub(crate) struct ExportCompta {
    pub(crate) annee: Annee,
    pub(crate) du: u32,
    pub(crate) au: u32,
    pub(crate) mois: Vec<Mois>,
    pub(crate) ecritures: Vec<Ecriture>,
    pub(crate) total_debit: Montant,
    pub(crate) total_credit: Montant,
    pub(crate) fichier: Option<PathBuf>,
    pub(crate) plan: String,
    pub(crate) avertissements: Vec<String>,
}

/// Une ecriture de l'export, telle que la route la rend : les montants en texte.
#[derive(Debug, Serialize)]
pub(crate) struct EcritureRendue {
    journal: documents::ecritures_comptables::CodeJournal,
    date: socle::date::Jour,
    compte: documents::ecritures_comptables::NumeroDeCompte,
    libelle: String,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    debit: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    credit: Montant,
    analytique: Option<String>,
    mois: socle::mois::Mois,
    auxiliaire: Option<documents::ecritures_comptables::NumeroDeCompte>,
    auxiliaire_libelle: Option<String>,
}

/// CE QUE L'ECRAN DIT DE L'EXPORT COMPTA : son titre, ce qu'il resume (ses mois, ses ecritures, l'equilibre du debit et
/// du credit, le fichier ecrit), le tableau des ecritures et le bouton qui ferme.
#[derive(Debug, Serialize)]
pub(crate) struct EcranDeLExportCompta {
    titre: String,
    resume: String,
    tableau: socle::ecran::TableauRendu,
    fermer: &'static str,
}

/// Ce que rend `export-compta` : sa phrase, l'annee et ses mois (de `du` a `au`), les ecritures et leurs totaux, le
/// fichier ecrit et sa boite (le telecharger, ou ouvrir son dossier), le plan comptable pris, et ce qu'il faut savoir.
#[derive(Debug, Serialize)]
pub(crate) struct ExportComptaRendu {
    phrase: socle::texte::Phrase,
    annee: Annee,
    du: u32,
    au: u32,
    mois: Vec<Mois>,
    ecritures: Vec<EcritureRendue>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    total_debit: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    total_credit: Montant,
    #[serde(skip_serializing_if = "Option::is_none")]
    fichier_ecrit: Option<socle::ecran::FichierEcrit>,
    plan: String,
    avertissements: Vec<String>,
    ecran: EcranDeLExportCompta,
}

impl crate::enveloppe::Dite for ExportComptaRendu {
    fn phrase(&self) -> &socle::texte::Phrase {
        &self.phrase
    }
}

impl ExportCompta {
    /// Ce que la route rend, et le fichier ecrit sous la compagnie `racine`, tel que sa boite le propose.
    pub(crate) fn rendu(self, racine: &Path) -> R<ExportComptaRendu> {
        let fichier = self.fichier.as_deref().map(NomDeFichier::du).transpose()?;
        let fichier_ecrit = match (&self.fichier, &fichier) {
            (Some(p), Some(nom)) => Some(socle::ecran::FichierEcrit::de(racine, p, format!("Export compta — {}", self.annee), format!("{} : les écritures de {}.", nom, self.annee))?),
            _ => None,
        };
        let phrase = match &fichier {
            Some(f) => socle::phrase!("Export comptable de {} : {} écritures, dans {} (le dossier des exercices).", self.annee, self.ecritures.len(), f),
            None => socle::phrase!("Export comptable de {} : {} écritures, rien n'est écrit.", self.annee, self.ecritures.len()),
        };
        let ecrit_dit = match &fichier {
            Some(f) => format!(" Écrit : {}.", f),
            None => String::new(),
        };
        let ecran = EcranDeLExportCompta {
            titre: format!("Export compta — {}", self.annee),
            resume: format!(
                "Mois {} — {} écritures, débit {} = crédit {}.{}",
                self.mois.iter().map(|m| m.mm()).collect::<Vec<_>>().join(", "),
                self.ecritures.len(),
                socle::texte::euros(self.total_debit),
                socle::texte::euros(self.total_credit),
                ecrit_dit
            ),
            tableau: tableau_des_ecritures(&self.ecritures),
            fermer: "Fermer",
        };
        Ok(ExportComptaRendu {
            phrase,
            annee: self.annee,
            du: self.du,
            au: self.au,
            mois: self.mois,
            ecritures: self
                .ecritures
                .into_iter()
                .map(|e| EcritureRendue {
                    journal: e.journal,
                    date: e.date,
                    compte: e.compte,
                    libelle: e.libelle,
                    debit: e.debit,
                    credit: e.credit,
                    analytique: e.analytique,
                    mois: e.mois,
                    auxiliaire: e.auxiliaire,
                    auxiliaire_libelle: e.auxiliaire_libelle,
                })
                .collect(),
            total_debit: self.total_debit,
            total_credit: self.total_credit,
            fichier_ecrit,
            plan: self.plan,
            avertissements: self.avertissements,
            ecran,
        })
    }
}

/// LE TABLEAU DES ECRITURES, tel que l'ecran le montre : une ligne par ecriture, le mois de sa date, le compte, le
/// libelle, le debit et le credit (a droite, sans rien quand ils sont nuls), l'analytique (discrete).
fn tableau_des_ecritures(ecritures: &[Ecriture]) -> socle::ecran::TableauRendu {
    use socle::ecran::{ColonneRendue, TableauRendu};
    // Un montant nul ne se montre pas : sa cellule est vide.
    let montant_montre = |m: Montant| (m != Montant::ZERO).then(|| socle::grandeurs::ecrit::texte::dit(m));
    let colonnes = vec![
        ColonneRendue::de_texte("Mois"),
        ColonneRendue::de_texte("Compte"),
        ColonneRendue::de_texte("Libellé"),
        ColonneRendue::de_nombres("Débit"),
        ColonneRendue::de_nombres("Crédit"),
        ColonneRendue::discrete("Analytique"),
    ];
    TableauRendu::de_lignes(
        colonnes,
        ecritures.iter().map(|e| vec![Some(e.date.mois_civil().mm()), Some(e.compte.to_string()), Some(e.libelle.clone()), montant_montre(e.debit), montant_montre(e.credit), e.analytique.clone()]),
    )
}

fn dossier_exercices(ctx: &Contexte) -> PathBuf {
    documents::DossierHorsDuMois::Exercices.sous(&ctx.racine)
}

/// Le journal de paie de l'annee (ou de `du` a `au`), et son fichier CSV.
/// Les mois pris sont ceux qui ont une saisie.
pub(crate) fn export_compta(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, annee: Annee, du: u32, au: u32, ecrire: bool) -> R<ExportCompta> {
    let plan = plan_comptable(ctx)?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let propre = documents::plan_comptable::PLAN_COMPTABLE.dans(&ctx.racine);
    let origine = documents::plan_comptable::origine(ctx)?;
    let mut mois: Vec<Mois> = Vec::new();
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).map_err(|e| e.reclasser(Classe::Refuse))?;
    for m in mois_de_l_annee(ctx, annee)? {
        let n = m.numero();
        if du <= n && n <= au && stock.a_une_saisie(m).map_err(|e| e.reclasser(Classe::Refuse))? {
            mois.push(m);
        }
    }
    if mois.is_empty() {
        return Err(refus(format!(
            "Aucune paie saisie en {}{}.",
            annee,
            if (du, au) == (1, 12) { String::new() } else { format!(" entre les mois {} et {}", du, au) }
        )));
    }
    let mut avert: Vec<String> = Vec::new();
    let mut ecritures: Vec<Ecriture> = Vec::new();
    let ecrits = documents::sorties_du_mois::mois_des_sorties(&ctx.racine)?;
    for &m in &mois {
        if !ecrits.contains(&m) {
            avert.push(format!("{} : saisi mais jamais écrit (pas de bulletin) -- pris quand même, depuis la saisie.", m));
        } else if !dsn_acceptee(ctx, m)? {
            avert.push(format!("{} : pas de DSN réelle acceptée au journal.", m));
        }
        let (du_mois, non_portees) = ecritures_du_mois(ctx, compagnie, m, &plan, &departs)?;
        ecritures.extend(du_mois);
        avert.extend(non_portees);
    }
    if !propre.exists() {
        avert.push("Plan comptable : celui livré avec le logiciel, à faire valider par le comptable (config/plan-comptable.json pour le remplacer).".to_string());
    }
    let zero = Montant::ZERO;
    let total_debit = ecritures.iter().fold(zero, |a, e| a + e.debit);
    let total_credit = ecritures.iter().fold(zero, |a, e| a + e.credit);
    let mut fichier = None;
    if ecrire {
        let dossier = dossier_exercices(ctx);
        std::fs::create_dir_all(&dossier).map_err(|e| en_os(&e, &dossier))?;
        let compta = documents::SorteDePieceProduite::Compta.prefixe();
        let nom = if (du, au) == (1, 12) { format!("{}{}.csv", compta, annee) } else { format!("{}{}_{:02}-{:02}.csv", compta, annee, du, au) };
        let f = dossier.join(nom);
        std::fs::write(&f, csv_compta(&ecritures)).map_err(|e| en_os(&e, &f))?;
        // L'export de l'annee entiere note les saisies qu'il a lues (`export_compta_a_jour`).
        let lues = match (du, au) == (JANVIER, DECEMBRE) {
            true => Some(compagnie::pieces_ecrites::EmpreinteNotee::Annee(empreintes_des_saisies(&ctx.lu, Mois::du_jour(&ctx.aujourdhui), annee)?)),
            false => None,
        };
        compagnie::pieces_ecrites::noter_piece_ecrite(&ctx.racine, &compagnie::pieces_ecrites::cle_de_piece(&f), lues, None, None, None)?;
        fichier = Some(f);
    }
    Ok(ExportCompta { annee, du, au, mois, ecritures, total_debit, total_credit, fichier, plan: origine, avertissements: avert })
}

/// LES SAISIES DE L'ANNEE, PAR LEUR EMPREINTE : `{"AAAA-MM": empreinte}` pour chaque mois saisi de l'annee, l'empreinte
/// de sa saisie (`engagement::stock::Stock::empreinte_de_la_saisie_du_mois` : ce qu'elle dit qui change la paie). Une saisie
/// illisible se refuse. L'export compta de l'annee la note en s'ecrivant (`noter_piece_ecrite`) : c'est ce qu'il a lu.
pub(crate) fn empreintes_des_saisies(lu: &droit::contexte::LuDeLaCompagnie, courant: Mois, annee: Annee) -> R<BTreeMap<socle::mois::Mois, socle::fichiers::EmpreinteDeSaisie>> {
    let mut m = BTreeMap::new();
    let stock = engagement::stock::Stock::du_dossier(&lu.racine, &lu.catalogues).map_err(|e| e.reclasser(Classe::Refuse))?;
    for mois in stock.mois_saisis(courant).map_err(|e| e.reclasser(Classe::Refuse))?.into_iter().filter(|x| x.annee() == annee) {
        if let Some(e) = stock.empreinte_de_la_saisie_du_mois(mois).map_err(|e| e.reclasser(Classe::Refuse))? {
            m.insert(mois, e);
        }
    }
    Ok(m)
}

/// L'EXPORT COMPTA DE L'ANNEE EST-IL A JOUR ? Un seul critere, celui des rappels (`routes::rappels`) et de
/// l'horloge d'une fictive (`horloge::l_annee`) : `Compta_<annee>.csv` existe, et les saisies de l'annee sont celles
/// qu'il a lues -- les empreintes notees au journal des ecritures en l'ecrivant (`empreintes_des_saisies`). Jamais la
/// date des fichiers : une fictive decompressee chez un visiteur a des dates qui ne disent rien. Un export dont le
/// journal ne dit pas ce qu'il a lu n'est pas celui du moteur (pose a la main) : il ne compte pas, comme une DSN que le
/// moteur n'a pas notee (`depart::mois_ecrit`).
pub(crate) fn export_compta_a_jour(lu: &droit::contexte::LuDeLaCompagnie, courant: Mois, annee: Annee) -> R<bool> {
    use compagnie::pieces_ecrites::EmpreinteNotee;
    let racine = &lu.racine;
    let f = documents::DossierHorsDuMois::Exercices.sous(racine).join(format!("{}{}.csv", documents::SorteDePieceProduite::Compta.prefixe(), annee));
    if !f.is_file() {
        return Ok(false);
    }
    let a_jour = |notee: EmpreinteNotee| -> R<bool> {
        match notee {
            EmpreinteNotee::Annee(lues) => Ok(lues == empreintes_des_saisies(lu, courant, annee)?),
            EmpreinteNotee::Saisie(saisie) => Err(socle::echec::erreur(
                Classe::DefautDuLogiciel,
                format!("Défaut du logiciel : l'export compta {} est noté avec l'empreinte d'un seul mois ({}), et non celles de l'année.", annee, saisie),
            )),
        }
    };
    // Le moteur ne l'a pas note : il ne l'a pas ecrit.
    Ok(compagnie::pieces_ecrites::piece_notee(racine, &f)?.and_then(|n| n.empreinte_saisie).map(a_jour).transpose()?.is_some_and(|oui| oui))
}

charge! {
    /// La charge de `export-compta` : l'annee, du mois au mois (toute l'annee sans eux), et l'apercu (rien n'est ecrit).
    #[derive(Debug)]
    pub(crate) struct ChargeExportCompta {
        annee: Annee = ANNEE,
        du: Option<u32> = dit("Du mois", "le premier mois, 1 à 12").avancee(),
        au: Option<u32> = dit("Au mois", "le dernier mois, 1 à 12").avancee(),
        apercu: Option<bool> = dit("Aperçu seulement", "vrai : dire ce qui s'écrirait, sans écrire").avancee(),
    }
}

/// La route `export-compta` : sans `du` ni `au`, de janvier a decembre.
pub(crate) fn export_compta_route(ctx: &Contexte, c: ChargeExportCompta) -> R<ExportComptaRendu> {
    let du = match c.du {
        Some(m) => m,
        None => JANVIER,
    };
    let au = match c.au {
        Some(m) => m,
        None => DECEMBRE,
    };
    export_compta(ctx, &variables_de_la_compagnie(&ctx.lu), c.annee, du, au, c.apercu != Some(true))?.rendu(&ctx.racine)
}

/// Le premier et le dernier mois d'une annee.
const JANVIER: u32 = 1;
const DECEMBRE: u32 = 12;

// ------------------------------------------------------------------ la cloture

// Les exercices clos (`config/exercices.json`) se lisent et s'ecrivent avec la porte des sorties d'un mois, qu'ils
// decident (`documents::sorties_du_mois`).
use documents::sorties_du_mois::{ecrire_exercices, lire_exercices, ExerciceNote, ExerciceRouvertNote, SortiesDuMois};

/// Les fichiers sous `d`, triés par chemin (les chemins se comparent composant par composant). Un dossier absent n'en a
/// aucun ; un dossier qui ne se lit pas se refuse.
fn fichiers_sous(d: &Path, out: &mut Vec<PathBuf>) -> R<()> {
    let rd = match std::fs::read_dir(d) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(en_os(&e, d)),
    };
    for e in rd {
        let p = e.map_err(|x| en_os(&x, d))?.path();
        if p.is_dir() {
            fichiers_sous(&p, out)?;
        } else if p.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

/// Fige l'annee et reunit ce qu'il faut garder en un zip. Refuse si un mois
/// de l'annee qui a des paies n'a pas de DSN reelle acceptee (`forcer` passe outre, et c'est ecrit dans
/// `exercices.json`), une annee deja close, et l'annee en cours.
pub(crate) fn cloturer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, annee: Annee, forcer: bool, qui: &str) -> R<ExerciceClos> {
    let mut tous = lire_exercices(&ctx.racine)?;
    if let Some(clos) = tous.de(annee) {
        return Err(refus(format!("L'exercice {} est déjà clos (le {}).", annee, clos.le.jour_de_paris().iso())));
    }
    if annee >= ctx.aujourdhui.annee() {
        return Err(refus(format!("L'exercice {} n'est pas fini : on clôture une année passée.", annee)));
    }
    let mois = mois_de_l_annee(ctx, annee)?;
    let mut sans_dsn: Vec<Mois> = Vec::new();
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).map_err(|e| e.reclasser(Classe::Refuse))?;
    for &m in &mois {
        if stock.a_une_saisie(m).map_err(|e| e.reclasser(Classe::Refuse))? && !dsn_acceptee(ctx, m)? {
            sans_dsn.push(m);
        }
    }
    if !sans_dsn.is_empty() && !forcer {
        return Err(refus(format!(
            "Pas de DSN réelle acceptée pour {}. La clôture vient APRÈS la dernière DSN ; déposer d'abord, ou forcer en le sachant.",
            sans_dsn.iter().map(Mois::to_string).collect::<Vec<_>>().join(", ")
        )));
    }

    // L'export compta fait partie de ce qu'on garde : on l'ecrit si absent.
    let (fichier_export, manques) = match export_compta(ctx, compagnie, annee, 1, 12, true) {
        Ok(e) => (e.fichier, Vec::new()),
        Err(e) if est_une_erreur_d_operation(&e) => (None, vec![format!("export compta : {}", e.phrase)]),
        Err(e) => return Err(e),
    };

    let dossier = dossier_exercices(ctx);
    std::fs::create_dir_all(&dossier).map_err(|e| en_os(&e, &dossier))?;
    let archive = dossier.join(format!("{}{}.zip", documents::SorteDePieceProduite::Exercice.prefixe(), annee));
    let mut entrees: Vec<Entree> = Vec::new();
    // Les engagements qui touchent l'annee : le fichier de chacun de ses mois, et celui du mois ou commence un engagement
    // qui court encore dans l'annee (un contrat commence l'annee d'avant).
    let mut fichiers_engagements: std::collections::BTreeSet<Mois> = std::collections::BTreeSet::new();
    for &m in &mois {
        fichiers_engagements.insert(m);
        for o in stock.du_mois(m).map_err(|e| e.reclasser(Classe::Refuse))? {
            fichiers_engagements.insert(o.place.fichier);
        }
    }
    for &f in &fichiers_engagements {
        if let Some(t) = engagement::stock::tel_quel(&ctx.racine, f)? {
            entrees.push(entree_tel_quel(t));
        }
    }
    // Les paies de chaque mois de l'annee.
    for &m in &mois {
        if let Some(t) = engagement::paies::tel_quel(&ctx.racine, m)? {
            entrees.push(entree_tel_quel(t));
        }
    }
    for m in &mois {
        let d = documents::DossierDuMois::Sorties.dans(&ctx.racine, *m);
        if d.is_dir() {
            let mut fichiers = Vec::new();
            fichiers_sous(&d, &mut fichiers)?;
            fichiers.sort();
            for p in fichiers {
                entrees.push(entree_fichier(&p, CheminRelatif::sous(&ctx.racine, &p)?.to_string())?);
            }
        }
    }
    // Les retours des organismes : les fichiers dont le nom commence par l'annee (AAAAMMJJ-HHMMSS_nature..). Ceux de
    // janvier suivant qui repondent a la DSN de decembre sont pris aussi : ils portent sur l'annee close.
    let (de_l_annee, suivante) = (annee.to_string(), format!("{}01", annee.suivante()?));
    // Les retours DSN a la racine des retours, ceux des DPAE sous `dpae/`.
    for canal in [envois::releve_retours::CanalDesRetours::Dsn, envois::releve_retours::CanalDesRetours::Dpae] {
        let d = canal.chemin(&ctx.racine);
        if d.is_dir() {
            let mut noms: Vec<(String, PathBuf)> = Vec::new();
            for e in std::fs::read_dir(&d).map_err(|e| en_os(&e, &d))? {
                let e = e.map_err(|x| en_os(&x, &d))?;
                noms.push((e.file_name().to_string_lossy().into_owned(), e.path()));
            }
            noms.sort_by(|a, b| a.1.cmp(&b.1));
            for (nom, p) in noms {
                if p.is_file() && (nom.starts_with(&de_l_annee) || nom.starts_with(&suivante)) {
                    entrees.push(entree_fichier(&p, CheminRelatif::sous(&ctx.racine, &p)?.to_string())?);
                }
            }
        }
    }
    let j = envois::journal::chemin(&ctx.racine);
    if j.exists() {
        entrees.push(entree_fichier(&j, envois::journal::DEPOTS.to_string())?);
    }
    let cfg = ctx.racine.join(socle::fichiers::CONFIG);
    let fiches: [&str; 6] = ["entreprise.json", "salaries.json", "spectacles.json", "organismes.json", "rubriques.json", "compteurs.json"];
    for nom in fiches {
        let p = cfg.join(nom);
        if p.exists() {
            entrees.push(entree_fichier(&p, CheminRelatif::sous(&ctx.racine, &p)?.to_string())?);
        }
    }
    let surcouche = droit::contexte::surcouche(annee)?;
    let bar = ctx.racine.join(surcouche.texte());
    if bar.exists() {
        entrees.push(entree_fichier(&bar, surcouche.texte().to_string())?);
    }
    if let Some(f) = &fichier_export {
        let nom = f.file_name().ok_or_else(|| refus("L'export compta n'a pas de nom de fichier."))?;
        entrees.push(entree_fichier(f, format!("compta/{}", nom.to_string_lossy()))?);
    }
    let aujourd_hui = ctx.aujourdhui;
    let lisez_moi = format!(
        "Exercice {} -- archive de cloture, PuppetPaie, le {}.\n\n\
         engagements/ les engagements de chaque mois ou ils commencent, et leurs paies validees\n\
         sorties/    bulletins, contrats (signes dans envoi/), DPAE, DSN, certificats, courriels\n\
         retours/    les reponses des organismes (net-entreprises, Urssaf DPAE)\n\
         journal/    le journal des depots\n\
         config/     les fiches telles qu'elles etaient a la cloture\n\
         compta/     le journal des ecritures de paie\n",
        annee, aujourd_hui.jj_mm_aaaa()
    );
    entrees.push(entree_ecrite("LISEZ-MOI.txt".to_string(), lisez_moi.into_bytes()));
    let n = entrees.len();
    let octets = zip(&entrees)?;
    std::fs::write(&archive, &octets).map_err(|e| en_os(&e, &archive))?;

    let empreinte = Empreinte::des_octets(&octets);
    let le = maintenant();
    let relatif = CheminRelatif::sous(&ctx.racine, &archive)?;
    tous.clos.insert(
        annee,
        ExerciceNote {
            le,
            qui: qui.to_string(),
            archive: relatif,
            octets: Octets::de(&octets),
            empreinte: empreinte.clone(),
            fichiers: n as u64,
            forcee: forcer && !sans_dsn.is_empty(),
            sans_dsn: if forcer { sans_dsn } else { Vec::new() },
        },
    );
    ecrire_exercices(&ctx.racine, &tous)?;
    // L'ANNEE EST DANS SON ARCHIVE, et l'archive est notee : ses sorties en vrac s'en vont. Elles se lisent desormais
    // dans l'archive (`SortiesDuMois`) ; une cloture qui echoue avant ce point n'a rien retire.
    for &m in &mois {
        let d = documents::DossierDuMois::Sorties.dans(&ctx.racine, m);
        match std::fs::remove_dir_all(&d) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(en_os(&e, &d)),
        }
    }
    Ok(ExerciceClos { annee, le, archive, octets: Octets::de(&octets), empreinte, fichiers: n, manques })
}

/// Un exercice clos : l'annee, quand, l'archive (son chemin, sa taille, son empreinte, le nombre de fichiers qu'elle
/// reunit), et ce qui n'a pu s'y archiver.
#[derive(Debug, serde::Serialize)]
pub(crate) struct ExerciceClos {
    pub(crate) annee: Annee,
    #[serde(with = "socle::paris::ecrit::seconde")]
    le: Moment,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    archive: PathBuf,
    octets: Octets,
    empreinte: Empreinte,
    pub(crate) fichiers: usize,
    pub(crate) manques: Vec<String>,
}

/// Un exercice rouvert : l'annee, depuis quand il etait clos, et son archive, qui reste.
#[derive(Debug, serde::Serialize)]
pub(crate) struct ExerciceRouvert {
    pub(crate) annee: Annee,
    #[serde(with = "socle::paris::ecrit::seconde")]
    etait_clos_depuis: Moment,
    archive: CheminRelatif,
}

/// Ce que fait la route `cloture` : clore l'exercice, ou le rouvrir.
#[derive(Debug, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum Cloture {
    Close(ExerciceClos),
    Rouverte(ExerciceRouvert),
}

charge! {
    /// La charge de `cloture` : l'annee, clore malgre un mois sans DSN acceptee (`forcer`), ou rouvrir ; `qui` : la
    /// ligne de commande ecrit `cli`, la page rien (`interface`). L'Historique la rend dans le geste qui clot une annee
    /// ouverte (`geste_de_cloture`) et dans celui qui rouvre une annee close (`ChargeCloture::rouvrir`).
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeCloture {
        annee: Annee = ANNEE,
        #[serde(skip_serializing_if = "Option::is_none")]
        forcer: Option<bool> = dit("Clore malgré tout", "vrai : clore malgré un mois sans DSN réelle acceptée").avancee(),
        #[serde(skip_serializing_if = "Option::is_none")]
        rouvrir: Option<bool> = dit("Rouvrir l'année", "vrai : rouvrir l'année close (son archive reste)").avancee(),
        #[serde(skip_serializing_if = "Option::is_none")]
        qui: Option<socle::forme::TexteDit> = dit("Qui", "qui clôt : la ligne de commande écrit cli ; la page ne le dit pas (interface)").avancee(),
    }
}

impl ChargeCloture {
    /// La charge qui rouvre l'annee `annee`.
    pub(crate) fn rouvrir(annee: Annee) -> ChargeCloture {
        ChargeCloture { annee, forcer: None, rouvrir: Some(true), qui: None }
    }
}

/// Le bouton qui clot une annee ouverte.
const CLOTURER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Clôturer l'exercice");

/// LE GESTE QUI CLOT L'ANNEE `annee`, ouverte : sa boite dit ce que la cloture fait et quand elle se refuse, et fait
/// cocher `forcer` (clore malgre un mois sans DSN acceptee). L'Historique le rend sur l'annee, et le rappel de la
/// cloture y mene.
pub(crate) fn geste_de_cloture(annee: Annee) -> R<crate::imprevus::GesteDeRoute<ChargeCloture, crate::SansCharge, crate::SansCharge>> {
    use crate::ouverture::aide;
    let charge = ChargeCloture { annee, forcer: None, rouvrir: None, qui: None };
    let cases = vec![crate::declaration::cle!(ChargeCloture, forcer)];
    let phrases = vec![
        format!("L'année se fige. {}", aide("cloture")?),
        aide("cloture_refus")?.to_string(),
        aide("cloture_forcer")?.to_string(),
    ];
    Ok(crate::imprevus::GesteDeRoute::avec_cases(crate::catalogue::Route::Cloture, charge, CLOTURER, cases, crate::SansCharge {}, crate::SansCharge {}).disant(phrases))
}

/// Retire la cloture : les sorties de l'annee reviennent en vrac depuis son archive. L'archive reste sur le disque :
/// elle dit ce qu'etait l'annee au moment ou on l'a fermee.
fn rouvrir_exercice(ctx: &Contexte, annee: Annee, qui: &str) -> R<ExerciceRouvert> {
    let mut tous = lire_exercices(&ctx.racine)?;
    let Some(clos) = tous.clos.remove(&annee) else {
        return Err(refus(format!("L'exercice {} n'est pas clos.", annee)));
    };
    // LES SORTIES DE L'ANNEE REVIENNENT EN VRAC, a l'octet pres, depuis son archive, avant que `exercices.json` ne la
    // dise ouverte (il la dit encore close : `du_mois` les lit dans l'archive) ; une reouverture qui echoue en route la
    // laisse close, ses pieces dans l'archive.
    for m in annee.les_mois() {
        SortiesDuMois::du_mois(&ctx.racine, m)?.remettre_en_vrac()?;
    }
    let (etait_clos_depuis, archive) = (clos.le, clos.archive.clone());
    let ExerciceNote { le, qui: clos_par, archive: a, octets, empreinte, fichiers, forcee, sans_dsn } = clos;
    tous.rouverts.push(ExerciceRouvertNote {
        le,
        qui: clos_par,
        archive: a,
        octets,
        empreinte,
        fichiers,
        forcee,
        sans_dsn,
        annee,
        rouvert_le: maintenant(),
        rouvert_par: qui.to_string(),
    });
    ecrire_exercices(&ctx.racine, &tous)?;
    Ok(ExerciceRouvert { annee, etait_clos_depuis, archive })
}

/// La route `cloture` : clore l'annee, ou la rouvrir.
pub(crate) fn cloture_route(ctx: &Contexte, c: ChargeCloture) -> R<Cloture> {
    let annee = c.annee;
    // Qui ecrit : la ligne de commande le dit (`cli`), la page non (l'interface).
    let qui = match c.qui {
        Some(q) => q.to_string(),
        None => compagnie::INTERFACE.to_string(),
    };
    if c.rouvrir == Some(true) {
        return rouvrir_exercice(ctx, annee, &qui).map(Cloture::Rouverte);
    }
    cloturer(ctx, &variables_de_la_compagnie(&ctx.lu), annee, c.forcer == Some(true), &qui).map(Cloture::Close)
}
