//! La route `dossier-salarie` : tous les documents de salaries sur une periode, en un ZIP (un dossier par salarie, un PDF
//! par categorie), ecrit dans `exports/dossiers/` ; `dossier-envoyer` en ecrit un par salarie, le sien.
//!
//! UN DOCUMENT REMIS NE SE REGENERE PAS (regle 4) : les bulletins d'un mois ecrit sont les pages memes de
//! `sorties/<mois>/Bulletins_<Mois>.pdf`, les certificats Conges Spectacles celles de `CertificatsCS_<Mois>.pdf` -- a
//! chaque salarie les siennes, rien de recalcule ni de reimprime ; ce qui ne se lit pas refuse. Les contrats, eux, se
//! recreent depuis la saisie (aucun compteur n'avance ; les numeros se lisent dans le fichier groupe archive ou dans la
//! saisie quand ils y sont figes) et portent en pied la mention « Reedite ». Le contrat signe (revenu de la signature, ou
//! depose par la compagnie quand il a ete signe hors du logiciel), l'AER, les documents de fin et les PDF de CoolPaie se
//! prennent tels quels, page a page, dedoublonnes.
//!
//! `dossier-envoyer` (`archives`) envoie ce dossier-ci, construit par `construire`.
//!
//! Le texte de CoolPaie se normalise par la table latine de `contexte::sans_accent` (Latin-1 et Latin etendu A) : un
//! accent hors de cette table n'est pas retire. Les chiffres des motifs de date et de nom de fichier sont les chiffres
//! ASCII. Un mois saisi est un mois que des engagements touchent (`engagements/`).

use droit::fiche::Lue as _;
use engagement::variables::VariablesDeLaCompagnie;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use socle::fichiers::NomDeFichier;
use socle::forme::AuMoinsUn;
use socle::mois::{Mois, PeriodeDemandee};

use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};

use engagement::calcul::Paie;
use documents::conges_spectacles::{self, ContratDuCertificat, MoisPaye};
use droit::contexte::{Contexte, IdSalarie};
use socle::date::Jour;
use engagement::numeros::{NumeroContrat, NumeroDeCertificat};
use documents::fiche_recapitulative::Recapitulatifs;
use documents::{CategorieDeDocument, SorteDePieceProduite};
use documents::sorties_du_mois::SortiesDuMois;
use documents::fabrique::{fusion_pieces, Temporaire};
use socle::echec::{erreur, Classe, Echec, R};

use crate::catalogue::{Acte, Fiche};
use crate::declaration::{charge, dit};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};

/// Un geste du dossier d'un salarie, que l'ecran du dossier rend (`archives::dossier_formes`).
const ECRAN: Ecran = Ecran::Geste(Place::Exports);

/// La route de ce module, et sa fiche.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::DossierSalarie,
    geste: "Assembler les documents de salariés en un ZIP, un dossier chacun.",
    charge: &DemandeDeDossier::CHARGE,
    exemple: r#"{"salaries":["FULLER"],"periode":"2026-11","categories":["bulletins","contrats","contrats-signes","certificats-cs","attestations","documents-fin","recapitulatif"],"apercu":true}"#,
    rend: "les pages, par salarié et par sorte (rien d'écrit en aperçu) ; le ZIP écrit et sa boîte (fichier_ecrit : le télécharger, ou ouvrir son dossier)",
    acte: Acte::Ecrit,
    phrase: 0,
    ecran: ECRAN,
}];


/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> Result<Rendu, Echec> {
    match porte.route {
        Route::DossierSalarie => en_json(dossier_salarie(porte.ctx, &charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for DossierRendu {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// `dossier-salarie` : le dossier construit (`construire`), un zip pour tous, et la boite qui propose de le telecharger
/// ou d'ouvrir son dossier.
fn dossier_salarie(ctx: &Contexte, demande: &DemandeDeDossier) -> R<DossierRendu> {
    let d = construire::<UnFichierPourTous>(ctx, demande)?;
    let qui = d.salaries.iter().map(|c| ctx.nomme(c)).collect::<Vec<_>>().join(", ");
    let ecrit = match &d.ecrit.0 {
        None => None,
        Some(f) => Some(socle::ecran::FichierEcrit::de(
            &ctx.racine,
            f,
            "Dossier écrit".to_string(),
            format!("{} : le dossier de {}.", NomDeFichier::du(f)?, socle::ecran::compte(d.salaries.len(), "salarié", "salariés")),
        )?),
    };
    let p = match &ecrit {
        Some(_) => socle::phrase!("Dossier de {} ({}) : écrit.", qui, d.periode),
        None => socle::phrase!("Dossier de {} ({}) : rien n'est écrit.", qui, d.periode),
    };
    let questions = crate::archives::questions_apres_le_dossier(ctx, demande.salaries.clone(), demande.periode, demande.categories.clone())?;
    DossierRendu::de(d, p, None, ecrit, questions)
}

/// CE QUE LE DOSSIER ECRIT, et donc ce qu'on en fait : un fichier pour tous (`UnFichierPourTous`, `dossier-salarie` : on
/// le telecharge ou on ouvre son dossier), ou un fichier par salarie, le sien (`UnFichierParSalarie`, `dossier-envoyer`
/// : chacun recoit le sien). L'envoi ne prend que le second (`envoyer_dossier`).
///
/// Ce que le dossier de salariés écrit, et donc ce qu'on en fait : le trait que `construire` suit.
pub(crate) trait RangementDuDossier: Sized {
    /// Rien d'ecrit : un apercu.
    fn rien() -> Self;
    /// Ecrit dans `dossier` les pages reunies de chaque salarie (`contenus`) et les preuves de ses signatures.
    fn ecrire(dossier: &Path, salaries: &[IdSalarie], contenus: &Contenus, preuves: &[(IdSalarie, Vec<PathBuf>)], cats: &[CategorieDeDocument], p: &PeriodeDemandee) -> R<Self>;
    /// Les fichiers ecrits, dans l'ordre.
    fn fichiers(&self) -> &[PathBuf];
}

/// UN FICHIER POUR TOUS : un zip, un dossier par salarie dedans ; pour un seul salarie, le sien, celui que l'envoi lui
/// ecrit (le meme nom, le meme contenu).
pub(crate) struct UnFichierPourTous(pub(crate) Option<PathBuf>);

impl RangementDuDossier for UnFichierPourTous {
    fn rien() -> Self {
        UnFichierPourTous(None)
    }
    fn ecrire(dossier: &Path, salaries: &[IdSalarie], contenus: &Contenus, preuves: &[(IdSalarie, Vec<PathBuf>)], cats: &[CategorieDeDocument], p: &PeriodeDemandee) -> R<Self> {
        Ok(UnFichierPourTous(Some(match salaries {
            [seul] => ecrire_le_sien(dossier, seul, contenus, preuves, cats, p)?,
            _ => ecrire_ensemble(dossier, salaries, contenus, preuves, p)?,
        })))
    }
    fn fichiers(&self) -> &[PathBuf] {
        self.0.as_slice()
    }
}

/// UN FICHIER PAR SALARIE, le sien, dans l'ordre des salaries : ce qui s'envoie.
pub(crate) struct UnFichierParSalarie(pub(crate) Vec<PathBuf>);

impl RangementDuDossier for UnFichierParSalarie {
    fn rien() -> Self {
        UnFichierParSalarie(Vec::new())
    }
    fn ecrire(dossier: &Path, salaries: &[IdSalarie], contenus: &Contenus, preuves: &[(IdSalarie, Vec<PathBuf>)], cats: &[CategorieDeDocument], p: &PeriodeDemandee) -> R<Self> {
        salaries.iter().map(|cle| ecrire_le_sien(dossier, cle, contenus, preuves, cats, p)).collect::<R<Vec<_>>>().map(UnFichierParSalarie)
    }
    fn fichiers(&self) -> &[PathBuf] {
        &self.0
    }
}

/// Le fichier d'un salarie : ce que ses pages ont reuni et les preuves de ses signatures (`ecrire_un`).
fn ecrire_le_sien(dossier: &Path, cle: &IdSalarie, contenus: &Contenus, preuves: &[(IdSalarie, Vec<PathBuf>)], cats: &[CategorieDeDocument], p: &PeriodeDemandee) -> R<PathBuf> {
    let siens: Vec<_> = contenu_de(contenus, cle).into_iter().flatten().cloned().collect();
    let ses_preuves: Vec<PathBuf> = preuves.iter().filter(|(c, _)| c == cle).flat_map(|(_, l)| l.iter().cloned()).collect();
    ecrire_un(dossier, cle, &siens, &ses_preuves, cats, p, cats.len() == 1)
}

// ------------------------------------------------------------------ les formes

charge! {
    /// La demande d'un dossier (la charge de `dossier-salarie` ; `dossier-envoyer` la compose) : les salaries nommes, la
    /// periode, les sortes de pieces nommees, et `apercu` pour dire ce qui s'ecrirait sans rien ecrire. Rien de coche
    /// ne vaut pas tout : une liste vide se refuse a la porte.
    #[derive(Debug, Clone)]
    pub(crate) struct DemandeDeDossier {
        pub(crate) salaries: AuMoinsUn<IdSalarie> = crate::archives::SALARIES_DU_DOSSIER,
        pub(crate) periode: socle::mois::PeriodeDemandee = crate::archives::PERIODE,
        pub(crate) categories: AuMoinsUn<CategorieDeDocument> = crate::archives::SORTES_DU_DOSSIER,
        pub(crate) apercu: Option<bool> = dit("Aperçu seulement", "vrai : dire ce qui serait assemblé, sans rien écrire"),
    }
}

/// Une table JSON dont les cles gardent l'ordre ou elles sont venues (les salaries, puis leurs categories).
#[derive(Debug, Clone, Serialize)]
#[serde(transparent, bound(serialize = "V: Serialize"))]
pub(crate) struct Ordonnee<V>(#[serde(serialize_with = "socle::ecriture::en_ordre")] pub(crate) Vec<(String, V)>);

impl<V> Default for Ordonnee<V> {
    fn default() -> Self {
        Ordonnee(Vec::new())
    }
}

impl<V> Ordonnee<V> {
    pub(crate) fn get(&self, cle: &str) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == cle).map(|(_, v)| v)
    }

    fn entree(&mut self, cle: &str, neuf: impl FnOnce() -> V) -> &mut V {
        let i = match self.0.iter().position(|(k, _)| k == cle) {
            Some(i) => i,
            None => {
                self.0.push((cle.to_string(), neuf()));
                self.0.len() - 1
            }
        };
        &mut self.0[i].1
    }
}

/// Ce que l'envoi du dossier a fait : les adresses servies, le nombre de messages, la boite qui envoie.
#[derive(Debug, Serialize)]
pub(crate) struct DossierEnvoye {
    pub(crate) partis: Vec<droit::fiche::Courriel>,
    pub(crate) messages: usize,
    pub(crate) expediteur: droit::fiche::Courriel,
}

/// Ce que rendent `dossier-salarie` et `dossier-envoyer` : la phrase, le dossier (ses salaries, ses categories, sa
/// periode, ses fichiers, ses pages par salarie et par categorie, ce qu'il dit), le libelle de chaque categorie, et
/// sous `envoi` ce que l'envoi a fait.
#[derive(Debug, Serialize)]
pub(crate) struct DossierRendu {
    phrase: Phrase,
    salaries: Vec<IdSalarie>,
    categories: Vec<CategorieDeDocument>,
    periode: String,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    fichiers: Vec<PathBuf>,
    pages: Ordonnee<Ordonnee<usize>>,
    avertissements: Vec<String>,
    refus: Vec<String>,
    libelles: Ordonnee<&'static str>,
    phrases: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    envoi: Option<DossierEnvoye>,
    /// Le fichier ecrit, tel que sa boite le propose : le telecharger, ou ouvrir son dossier.
    #[serde(skip_serializing_if = "Option::is_none")]
    fichier_ecrit: Option<socle::ecran::FichierEcrit>,
    /// L'ecran du dossier, qui se pose a la place de celui ou le geste s'est fait : ce qu'il a fait, puis ses gestes.
    page_ensuite: crate::ecran::ApresLeGeste,
    #[serde(flatten)]
    ecran: crate::archives::EcranDuDossier,
}

impl DossierRendu {
    /// Le dossier rendu, le fichier ecrit que sa boite propose (`fichier` : le telecharger, ou ouvrir son dossier), et
    /// l'ecran du dossier : ses refus et ses avertissements, son rang (son titre, une ligne par salarie, ses pages par
    /// categorie, et les fichiers ecrits quand aucune boite ne les propose), puis `questions` : ses cases et ses gestes.
    pub(crate) fn de<E: RangementDuDossier>(d: Dossier<E>, phrase: Phrase, envoi: Option<DossierEnvoye>, fichier: Option<socle::ecran::FichierEcrit>, questions: crate::archives::QuestionsDuDossier) -> R<DossierRendu> {
        let phrases = d.avertissements.iter().chain(&d.refus).cloned().collect();
        let lignes = d
            .salaries
            .iter()
            .map(|s| {
                // Un salarie sans piece n'a pas de pages.
                let pages: Vec<String> = match d.pages.get(s.as_str()) {
                    Some(p) => CategorieDeDocument::TOUTES.iter().filter_map(|c| p.get(c.texte()).map(|n| format!("{} : {} p.", c.libelle(), n))).collect(),
                    None => Vec::new(),
                };
                if pages.is_empty() {
                    format!("{} : aucune page", s.as_str())
                } else {
                    format!("{} : {}", s.as_str(), pages.join(" · "))
                }
            })
            .collect();
        let mut lignes: Vec<String> = lignes;
        let noms = d.ecrit.fichiers().iter().map(|f| NomDeFichier::du(f).map(String::from)).collect::<R<Vec<_>>>()?;
        if fichier.is_none() && !noms.is_empty() {
            lignes.push(format!("Écrit : {}", noms.join(", ")));
        }
        use socle::ecran::EtatDEcran;
        let encarts = d.refus.iter().map(|r| crate::Encart::de(EtatDEcran::Refuse, "", r.as_str())).chain(d.avertissements.iter().map(|a| crate::Encart::de(EtatDEcran::Information, "", a.as_str()))).collect();
        let rang = crate::ecran::RangDeLEcran::dit(format!("Dossier — {}", d.periode), lignes);
        let ecran = crate::ecran::EcranRendu { encarts, cases: questions.cases, gestes: questions.gestes, rangs: vec![rang], ..crate::ecran::EcranRendu::vide() };
        Ok(DossierRendu {
            page_ensuite: crate::ecran::ApresLeGeste::PoserLEcran,
            ecran,
            phrase,
            salaries: d.salaries,
            categories: d.categories,
            periode: d.periode,
            fichiers: d.ecrit.fichiers().to_vec(),
            pages: d.pages,
            avertissements: d.avertissements,
            refus: d.refus,
            libelles: Ordonnee(CategorieDeDocument::TOUTES.iter().map(|c| (c.texte().to_string(), c.libelle())).collect()),
            phrases,
            envoi,
            fichier_ecrit: fichier,
        })
    }
}

// ------------------------------------------------------------------ les categories

/// Le nom que le fichier d'une categorie porte.
fn nom_de(c: CategorieDeDocument) -> &'static str {
    match c {
        CategorieDeDocument::Bulletins => "Bulletins",
        CategorieDeDocument::Contrats => "Contrats",
        CategorieDeDocument::ContratsSignes => "Contrats-signes",
        CategorieDeDocument::CertificatsCs => "Certificats-Conges-Spectacles",
        CategorieDeDocument::Attestations => "Attestations-employeur",
        CategorieDeDocument::DocumentsFin => "Documents-de-fin",
        CategorieDeDocument::Recapitulatif => "Fiche-recapitulative",
    }
}

const PIED_REEDITE: &str = "Réédité par PuppetPaie le {} depuis les données de paie — numéros et montants identiques au document remis ; mise en page d'aujourd'hui.";


// ------------------------------------------------------------------ les refus

#[track_caller]
fn erreur_operation(message: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, message)
}

// ------------------------------------------------------------------ la fabrique de PDF

fn texte_pdf(chemin: &Path) -> R<Vec<String>> {
    let (pages, _) = fabrique_pdf::lecture::texte(chemin).map_err(documents::fabrique::echec)?;
    pages.iter().map(|p| p.lu().map_err(documents::fabrique::echec)).collect()
}

fn pages_pdf(chemin: &Path) -> R<usize> {
    fabrique_pdf::lecture::pages(&[chemin.to_path_buf()])
        .map(|n| n[0])
        .map_err(documents::fabrique::echec)
}

fn compter(octets: &[u8]) -> R<usize> {
    fabrique_pdf::lecture::charger(octets).map(|d| d.get_pages().len()).map_err(documents::fabrique::echec)
}

/// Le pied « reedite » sur chaque page d'un PDF du dossier de travail, en place.
fn marquer(chemin: &Path, aujourdhui: &Jour) -> R<()> {
    let nom = chemin.to_string_lossy().into_owned();
    let octets = disque::fichiers::octets(chemin).map_err(|e| socle::echec::du_disque(chemin, &e))?;
    let pied = PIED_REEDITE.replace("{}", &aujourdhui.jj_mm_aaaa());
    let marque = fabrique_pdf::marquage::marquer(&octets, &pied).map_err(|r| documents::fabrique::echec(r).reformuler(|p| format!("{} : {}", nom, p)))?;
    std::fs::write(chemin, marque).map_err(|e| socle::echec::du_disque(chemin, &e))
}

// ------------------------------------------------------------------ la periode


/// La periode `p` dans les phrases et le courriel du dossier.
fn libelle_de(p: &PeriodeDemandee) -> String {
    match p {
        PeriodeDemandee::Mois(m) => m.libelle(socle::mois::Graphie::Accentuee),
        PeriodeDemandee::Annee(a) => a.to_string(),
        PeriodeDemandee::Toutes => "toute la période".to_string(),
    }
}

/// La periode `p` dans le nom des fichiers du dossier.
fn nom_de_la_periode(p: &PeriodeDemandee) -> String {
    match p {
        PeriodeDemandee::Mois(m) => m.to_string(),
        PeriodeDemandee::Annee(a) => a.to_string(),
        PeriodeDemandee::Toutes => "toute-la-periode".to_string(),
    }
}

// ------------------------------------------------------------------ ce qu'on rend

/// Une page du dossier, d'ou qu'elle vienne.
struct Page {
    categorie: CategorieDeDocument,
    cle: IdSalarie,
    /// L'ordre de lecture dans sa categorie : son mois, puis son jour ; une page sans jour (le bulletin du mois, un
    /// contrat, une attestation) se lit avant les jours de son mois. Un recapitulatif n'a pas de mois : ses pages gardent
    /// l'ordre ou elles viennent.
    tri: Option<(Mois, Option<Jour>)>,
    /// Le PDF d'ou la page est tiree.
    source: PathBuf,
    /// La page dans ce PDF (0 = la premiere).
    numero: usize,
}

pub(crate) struct Dossier<E> {
    pub(crate) salaries: Vec<IdSalarie>,
    pub(crate) categories: Vec<CategorieDeDocument>,
    pub(crate) periode: String,
    pub(crate) ecrit: E,
    /// `{cle: {categorie: n}}`, dans l'ordre ou les cles et les categories sont apparues.
    pub(crate) pages: Ordonnee<Ordonnee<usize>>,
    avertissements: Vec<String>,
    refus: Vec<String>,
    /// Les PDF de contrats signes hors du logiciel deja pris (un contrat court sur plusieurs mois).
    deposes_vus: HashSet<PathBuf>,
}


// ------------------------------------------------------------------ les noms de fichier

/// Les noms du dossier `d` des sorties d'un mois qui commencent par `prefixe` et finissent par `suffixe`, dans
/// l'ordre des noms.
fn noms_commencant_finissant(sorties: &SortiesDuMois, d: documents::DossierDuMois, prefixe: &str, suffixe: &str) -> R<Vec<NomDeFichier>> {
    Ok(sorties
        .noms(d)?
        .into_iter()
        .filter(|n| {
            let n = n.texte();
            n.len() >= prefixe.len() + suffixe.len() && n.starts_with(prefixe) && n.ends_with(suffixe)
        })
        .collect())
}

/// `glob("Contrat*_<cle>_*_signe.pdf")` : les exemplaires contresignes (`envois::releve_signatures::souche_contresignee`)
/// dont la souche porte `_<cle>_` apres `Contrat`.
fn contrats_signes_de(sorties: &SortiesDuMois, cle: &IdSalarie) -> R<Vec<NomDeFichier>> {
    let marque = format!("_{}_", cle);
    Ok(noms_commencant_finissant(sorties, documents::PieceDuMois::Contrat.dossier(), SorteDePieceProduite::Contrat.prefixe(), "")?
        .into_iter()
        .filter(|n| {
            let n = n.texte();
            let reste = match envois::releve_signatures::souche_contresignee(n).and_then(SorteDePieceProduite::du_nom) {
                Some((SorteDePieceProduite::Contrat, reste)) => Some(reste),
                _ => None,
            };
            reste.is_some_and(|r| r.contains(&marque))
        })
        .collect())
}

/// Les numéros de contrat d'un nom de fichier que le logiciel a écrit : des capitales, des chiffres, un point, deux
/// chiffres, un point, des chiffres ; chacun se lit (`NumeroContrat::lire`).
fn numeros_de_contrat(nom: &str) -> R<Vec<NumeroContrat>> {
    let c: Vec<char> = nom.chars().collect();
    let chiffres = |de: usize| c.get(de..).into_iter().flatten().take_while(|x| x.is_ascii_digit()).count();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let lettres = c[i..].iter().take_while(|x| x.is_ascii_uppercase()).count();
        let mut fini = None;
        if lettres > 0 {
            let a = i + lettres;
            let n1 = chiffres(a);
            let b = a + n1;
            if n1 > 0 && c.get(b) == Some(&'.') && chiffres(b + 1) == 2 && c.get(b + 3) == Some(&'.') {
                let n3 = chiffres(b + 4);
                if n3 > 0 {
                    fini = Some(b + 4 + n3);
                }
            }
        }
        match fini {
            Some(f) => {
                out.push(NumeroContrat::lire(&c[i..f].iter().collect::<String>())?);
                i = f;
            }
            None => i += 1,
        }
    }
    Ok(out)
}

/// Le nom d'un salarie pour un nom de fichier : ce qui n'est ni chiffre, ni lettre ASCII, ni tiret devient un tiret.
fn nom_salarie(cle: &str) -> String {
    let mut sortie = String::new();
    let mut dans_un_trou = false;
    for c in cle.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            sortie.push(c);
            dans_un_trou = false;
        } else if !dans_un_trou {
            sortie.push('-');
            dans_un_trou = true;
        }
    }
    let net = sortie.trim_matches('-').to_string();
    if net.is_empty() {
        "salarie".to_string()
    } else {
        net
    }
}

// ------------------------------------------------------------------ les mois PuppetPaie

pub(crate) fn cle_de(p: &Paie) -> IdSalarie {
    p.salarie.id.clone()
}

/// Ce qui peut partir de `mois` (`engagement::etats::validees_du_mois`) : la saisie des engagements valides et leurs paies
/// ecrites, sans numeros ; un mois sans saisie n'a rien.
/// Le chapitre refuse d'un salarie ne ferme pas le dossier des autres : il se rend a part (`PaieDeCote`).
pub(crate) fn charger(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<(engagement::saisie::VueDuMois, Vec<Paie>, Vec<engagement::etats::PaieDeCote>)> {
    let vide = engagement::saisie::VueDuMois::vide(mois);
    Ok(match engagement::etats::validees_du_mois_et_de_cote(ctx, compagnie, vide.mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?, &|_| true)? {
        Some(x) => x,
        None => (vide, Vec::new(), Vec::new()),
    })
}

/// `numeroter` d'un mois dont les numeros ne sont pas dans l'archive : les compteurs en attente
/// d'un mois a l'autre restent dans `attente`, comme `Contexte._compteurs_en_attente`.
fn numeroter(ctx: &Contexte, data: &engagement::saisie::VueDuMois, paies: &mut [Paie], attente: &mut HashMap<socle::mois::Annee, engagement::numeros::NumeroDeBulletin>) -> R<()> {
    Ok(documents::ecrire_documents::numeroter_en_attente(ctx, paies, data.mois.annee(), attente, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?)?)
}



/// Le contrat d'un seul mois, tel que son certificat le couvre : sa paie, au brut et a la base conge du calcul.
pub(crate) fn contrat_du_certificat(p: &Paie) -> R<ContratDuCertificat> {
    Ok(ContratDuCertificat { engagement: p.engagement.clone(), salarie: p.salarie.fiche.clone(), mois_payes: vec![MoisPaye::de(p)?] })
}

/// Ce que l'ancien logiciel a verse en `mois` pour un contrat qui continue ici : le brut, les cachets (une ligne, aux
/// jours que le bulletin imprime) et les jours travailles. `None` sans bulletin qui donne ses jours et ses cachets : le
/// mois reste parmi les manquants (rien ne se devine). `plafonne` : un plafond de la convention s'applique a ce contrat
/// (`engagement::calcul::plafond_conges_spectacles`).
fn verse_par_l_ancien_logiciel(i: &engagement::importe::Importe, regles: &droit::catalogue::Regles, mois: socle::mois::Mois, plafonne: bool) -> Option<MoisPaye> {
    let p = i.paies().get(&mois)?;
    let brut = p.brut?;
    let dates: Vec<Jour> = p.dates.iter().flat_map(|d| d.jours()).collect();
    let ligne = p.lignes.iter().find(|l| l.rubrique.as_ref().is_some_and(|c| regles.de(c) == droit::catalogue::CACHET))?;
    // Les cachets que la ligne paie.
    let Some(engagement::ligne::PaiementDeLigne::Cachets(cachets, _)) = ligne.paiement else { return None };
    if dates.is_empty() {
        return None;
    }
    let jours = socle::grandeurs::Jours::de_dates(socle::compte::Compte::de(dates.iter()));
    // Sa base conge : celle que sa DSN a declaree (base 27, S21.G00.78). Sans elle, le brut quand aucun plafond ne
    // s'applique au contrat : c'est alors la regle (Audiens, fiche « Plafonds conventionnels » : « À défaut, il convient
    // d'appliquer la règle générale ») ; sous un plafond, la base ne se lit pas : le mois reste parmi les manquants.
    let base_conge = match p.bases.get(&droit::base_assujettie::BaseAssujettie::CongesSpectacles) {
        Some(b) => *b,
        None if !plafonne => brut,
        None => return None,
    };
    Some(MoisPaye { fin: mois.dernier_jour(), dates_travail: dates, cachets, jours, heures: None, brut: brut.au_centime(), base_conge: base_conge.au_centime() })
}

/// `paie_du_contrat_entier` : le contrat sur tous ses mois, pour son certificat, lu sans recalcul : chaque mois d'avant
/// dans la paie validee de l'engagement (`engagement::etats::paie_ecrite_de`), ou ce que l'ancien logiciel a verse, et
/// le dernier dans `p`. Rend le contrat du certificat et les mois du contrat dont aucune paie n'est ecrite.
fn paie_du_contrat_entier(ctx: &Contexte, p: &Paie) -> R<(ContratDuCertificat, Vec<Mois>)> {
    let eng = &p.engagement;
    let cle = cle_de(p);
    let mut manquants: Vec<Mois> = Vec::new();
    // Un contrat commence dans l'ancien logiciel : ses mois d'avant sont ceux que l'engagement importe a verses.
    let cherche = engagement::saisie::Carte { salarie: Some(p.salarie.id.clone()), debut: Some(eng.contrat().debut()), numero: eng.numero.clone(), ..Default::default() };
    let importe = engagement::importe::continue_par(&ctx.lu, &cherche).map_err(|e| e.reclasser(Classe::Illisible))?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs).map_err(|e| e.reclasser(Classe::Illisible))?;
    let plafonne = engagement::calcul::plafond_conges_spectacles(ctx, p.spectacle.as_ref(), &p.salarie)?.is_some();
    let regles = ctx.lu.regles()?;
    let mut mois_payes: Vec<MoisPaye> = Vec::new();
    for &m in eng.mois_du_contrat()?.iter().filter(|m| **m < eng.mois) {
        let ecrite = match eng.numero.as_ref() {
            Some(n) => engagement::etats::paie_ecrite_de(ctx, m, &cle, n, &departs)?,
            None => None,
        };
        let lu = match ecrite {
            Some(x) => Some(MoisPaye::de_la_paie_ecrite(&x.paie)?),
            None => importe.as_ref().and_then(|i| verse_par_l_ancien_logiciel(i, &regles, m, plafonne)),
        };
        match lu {
            Some(mut mp) => {
                let mut tout_lu = true;
                if let Some(n) = eng.numero.as_ref() {
                    tout_lu = rappels_d_un_autre_contrat(ctx, m, &cle, n, &departs, &mut mp)?;
                }
                if !tout_lu {
                    manquants.push(m);
                }
                mois_payes.push(mp)
            }
            None => manquants.push(m),
        }
    }
    let mut dernier = MoisPaye::de(p)?;
    if let Some(n) = eng.numero.as_ref() {
        if !rappels_d_un_autre_contrat(ctx, eng.mois, &cle, n, &departs, &mut dernier)? {
            manquants.push(eng.mois);
        }
    }
    mois_payes.push(dernier);
    Ok((ContratDuCertificat { engagement: eng.clone(), salarie: p.salarie.fiche.clone(), mois_payes }, manquants))
}

/// LES RAPPELS DE SALAIRE DU CONTRAT `numero` DU SALARIE `cle` QUE LES PAIES VALIDEES DE SES AUTRES CONTRATS VERSENT EN
/// `mois`, ajoutes au mois `mp` de son certificat (`MoisPaye::avec_les_rappels_d_un_autre_contrat`). Un versement de
/// rappels d'un contrat fini (`engagement::rappel::Versement`) est d'un mois d'apres la fin du contrat : il n'est d'aucun
/// mois du certificat, qui part avec cette fin. Rend faux quand la paie validee d'un autre contrat de ce mois ne se lit
/// pas : ses rappels peuvent manquer, et le certificat compte ce mois parmi ceux qui manquent. Un engagement en saisie
/// n'a rien verse.
fn rappels_d_un_autre_contrat(
    ctx: &Contexte, mois: Mois, cle: &IdSalarie, numero: &engagement::numeros::NumeroContrat, departs: &engagement::departs::Departs,
    mp: &mut MoisPaye,
) -> R<bool> {
    let mut tout_lu = true;
    for e in engagement::etats::tels_qu_ecrits(ctx, mois, departs)? {
        let o = e.objet();
        if o.carte().salarie.as_ref() != Some(cle) || o.carte().numero.as_ref() == Some(numero) || e.valide().is_none() {
            continue;
        }
        match e.paie_ecrite(&ctx.racine, mois)? {
            Some(pe) => mp.avec_les_rappels_d_un_autre_contrat(&pe.paie.rappels, numero)?,
            None => tout_lu = false,
        }
    }
    Ok(tout_lu)
}

/// Un certificat du : `(salarie, debut du contrat, contrat du certificat)`.
pub(crate) type Du = (IdSalarie, socle::date::Jour, Option<ContratDuCertificat>);

/// `certificats_dus` : un certificat par contrat qui FINIT, pour le contrat entier quand il deborde
/// du mois. Rend les certificats (dans l'ordre ou ils sont dus) et les avertissements.
pub(crate) fn certificats_dus(ctx: &Contexte, paies: &[Paie]) -> R<(Vec<Du>, Vec<String>)> {
    let mut dus: Vec<Du> = Vec::new();
    let mut avertissements = Vec::new();
    let poser = |dus: &mut Vec<Du>, cle: IdSalarie, debut: socle::date::Jour, v: Option<ContratDuCertificat>| match dus.iter_mut().find(|d| d.0 == cle && d.1 == debut) {
        Some(d) => d.2 = v,
        None => dus.push((cle, debut, v)),
    };
    for p in paies {
        // Le certificat suit la declaration a la caisse (`caisse_conges::affilie`, code du travail D. 7121-41) : « Un
        // certificat d'emploi doit etre remis au salarie par son employeur a l'issue de chacun de ses contrats de
        // travail » d'artiste ou de technicien « embauche sous contrat a duree determinee de moins de 12 mois », CDD de
        // droit commun ou d'usage (fiche Audiens, `majoration-caisses-conges/audiens-fiche-pratique-conges-spectacles-
        // 202302.txt`, l. 20-31). Un permanent, un contrat de douze mois ou plus n'en ont pas.
        // Un versement de rappels d'un contrat fini (`Engagement::fini_avant_son_mois`) : son certificat est parti avec la
        // fin du contrat.
        if p.engagement.fini_avant_son_mois() || !p.declaree_a_la_caisse_des_conges()? {
            continue;
        }
        let (cle, debut) = (cle_de(p), p.engagement.contrat().debut());
        let place = p.engagement.place_du_mois()?;
        if let engagement::PlaceDuMois::Premier | engagement::PlaceDuMois::Milieu = place {
            poser(&mut dus, cle, debut, None);
        } else if place == engagement::PlaceDuMois::Seul {
            poser(&mut dus, cle, debut, Some(contrat_du_certificat(p)?));
        } else {
            let (entier, manquants) = paie_du_contrat_entier(ctx, p)?;
            poser(&mut dus, cle, debut, Some(entier));
            if !manquants.is_empty() {
                avertissements.push(format!(
                    "Certificat Congés Spectacles du contrat {} : aucune paie sur le disque pour {} : il ne porte que les mois présents.",
                    p.engagement.numero.iter().map(ToString::to_string).collect::<String>(),
                    manquants.iter().map(|m| m.libelle(socle::mois::Graphie::Accentuee)).collect::<Vec<_>>().join(", ")
                ));
            }
        }
    }
    Ok((dus, avertissements))
}

/// Les pages d'un mois de PuppetPaie, pour les salaries demandes.
///
/// `contrats_vus` : les contrats (le salarie et son numero) deja reedites par un mois precedent. Un contrat
/// plurimensuel est sur la paie de chacun de ses mois, mais c'est UN contrat : il ne sort qu'une
/// fois, a son premier mois. Deux salaries peuvent porter le meme numero (il est unique par individu, CCH-12).
fn mois_puppetpaie<E>(
    ctx: &Contexte,
    compagnie: &VariablesDeLaCompagnie,
    le_mois: Mois,
    cles: &HashSet<IdSalarie>,
    categories: &HashSet<CategorieDeDocument>,
    tmp: &Path,
    d: &mut Dossier<E>,
    aujourdhui: &Jour,
    contrats_vus: &mut HashSet<(IdSalarie, NumeroContrat)>,
    attente: &mut HashMap<socle::mois::Annee, engagement::numeros::NumeroDeBulletin>,
) -> R<Vec<Page>> {
    let mut pages = Vec::new();
    let mois = &le_mois.to_string();
    let sorties = SortiesDuMois::du_mois(&ctx.racine, le_mois)?;
    let etiq = le_mois.etiquette();
    let (_, paies, de_cote) = charger(ctx, compagnie, le_mois)?;
    for refusee in de_cote.iter().filter(|r| r.salarie.as_ref().is_some_and(|s| cles.contains(s))) {
        d.avertissements.push(refusee.phrase());
    }
    // Les documents du mois sont partis quand une paie porte le numero de son bulletin (ecrit a son depart).
    let numerote = |p: &Paie| p.numero_bulletin.is_some();
    let ecrit = paies.iter().any(numerote);
    let siennes: Vec<usize> = (0..paies.len()).filter(|i| cles.contains(&cle_de(&paies[*i]))).collect();
    if siennes.is_empty() {
        return Ok(pages);
    }
    let ent = ctx.pour_un_modele(&ctx.entreprise_du_mois(le_mois));
    let lib = le_mois.libelle(socle::mois::Graphie::Accentuee);

    // Les paies dont on tire les contrats d'un mois pas encore ecrit : celles de la saisie
    // dont chaque engagement porte son numero.
    let mut paies_contrats: Vec<Paie> = Vec::new();
    let mut siennes_contrats: Vec<usize> = Vec::new();
    if !ecrit {
        if categories.contains(&CategorieDeDocument::Bulletins) || categories.contains(&CategorieDeDocument::CertificatsCs) {
            d.avertissements.push(format!(
                "{} : aucun document n'est encore parti, ni bulletin ni certificat à rééditer.",
                lib
            ));
        }
        // Un engagement valide porte son numero, ecrit a sa validation ; un engagement en saisie n'en a
        // pas, et un numero ne s'invente pas.
        let (data, mut figees, _) = charger(ctx, compagnie, le_mois)?;
        let partis: Vec<usize> = (0..figees.len()).filter(|i| cles.contains(&cle_de(&figees[*i])) && figees[*i].engagement.numero.is_some()).collect();
        if partis.is_empty() {
            if categories.contains(&CategorieDeDocument::Contrats) {
                d.refus.push(format!("{} : contrats non réédités — aucun n'est parti à la signature, et un numéro ne s'invente pas.", lib));
            }
        } else {
            numeroter(ctx, &data, &mut figees, attente)?;
            siennes_contrats = partis;
            paies_contrats = figees;
        }
    }
    let mut cles_des_siennes: Vec<IdSalarie> = siennes.iter().map(|i| cle_de(&paies[*i])).collect();
    cles_des_siennes.sort();
    cles_des_siennes.dedup();

    // 1. Les bulletins, tels qu'ils sont partis (regle 4 : un document remis ne se regenere pas) : la piece que le
    // salarie a recue pour le mois (`depart::fabriquer_documents`, `envoi/Bulletin_<cle>_<Mois>.pdf`), qui porte tous ses
    // bulletins numerotes. Rien ne se recalcule ni ne se reimprime : un moteur qui a change de calcul depuis envoie quand
    // meme ce que le salarie a recu. Une piece qui manque refuse, sans repli.
    if categories.contains(&CategorieDeDocument::Bulletins) && ecrit {
        for cle in &cles_des_siennes {
            if !siennes.iter().any(|i| cle_de(&paies[*i]) == *cle && numerote(&paies[*i])) {
                continue;
            }
            let bulletin = documents::PieceDuMois::Bulletin;
            let Some(piece) = sorties.fichier(bulletin.dossier(), &envois::envoi::nom_de_la_piece(bulletin, cle, &etiq)?)? else {
                // Le dossier ou il se range, tel que la compagnie le voit (`sorties/<mois>/envoi`).
                let ou = documents::PieceDuMois::Bulletin.dossier().chemin(le_mois);
                return Err(erreur_operation(format!(
                    "{}, {} : son bulletin n'est pas dans {}/. Un bulletin remis ne se réimprime pas : rien n'est envoyé à sa place.",
                    lib, cle, ou
                )));
            };
            for n in 0..pages_pdf(&piece)? {
                pages.push(Page { categorie: CategorieDeDocument::Bulletins, cle: cle.clone(), tri: Some((le_mois, None)), source: piece.clone(), numero: n });
            }
        }
    }

    // 2. Les contrats : ceux du mois ecrit portent les numeros de leur engagement valide.
    if categories.contains(&CategorieDeDocument::Contrats) {
        let (source, indices): (&Vec<Paie>, &Vec<usize>) = if ecrit { (&paies, &siennes) } else { (&paies_contrats, &siennes_contrats) };
        let mut cles_contrats: Vec<IdSalarie> = indices.iter().map(|i| cle_de(&source[*i])).collect();
        cles_contrats.sort();
        cles_contrats.dedup();
        for cle in &cles_contrats {
            // Les contrats ecrits de ce salarie (`engagement::contrat_a_signer`), quelle que soit leur nature.
            let (mut a_lui, mut sans): (Vec<Paie>, usize) = (Vec::new(), 0);
            for p in indices.iter().map(|i| &source[*i]).filter(|p| cle_de(p) == *cle) {
                if !engagement::contrat_a_signer(&ctx.lu, &p.engagement)? {
                    continue;
                }
                match p.engagement.numero.as_ref() {
                    Some(n) if contrats_vus.contains(&(cle.clone(), n.clone())) => {}
                    Some(_) => a_lui.push(p.clone()),
                    None => sans += 1,
                }
            }
            contrats_vus.extend(a_lui.iter().filter_map(|p| p.engagement.numero.clone().map(|n| (cle.clone(), n))));
            if sans > 0 {
                d.refus.push(format!("{}, {} : {}.", lib, cle, socle::ecran::compte(sans, "contrat sans numéro lu, non réédité", "contrats sans numéro lu, non réédités")));
            }
            if a_lui.is_empty() {
                continue;
            }
            // Chaque contrat avec le modele et le nombre de pages de son depart ; un contrat qui n'est pas parti, avec ceux qu'il
            // suit.
            let journal = envois::journal::lu(&ctx.racine)?;
            for (rang, p) in a_lui.iter().enumerate() {
                let chemin = tmp.join(format!("C_{}_{}_{}.pdf", cle, mois, rang));
                let parti = envois::etats::contrat_parti(&journal.lignes, &journal.departs, cle, p.engagement.numero.as_ref());
                let modele = crate::modeles_contrat::du_contrat_parti(ctx, parti.as_ref().and_then(|x| x.modele.as_ref()), p)?;
                let tant = match &parti {
                    Some(x) => documents::contrat::Pages::du_depart(x.pages),
                    None => documents::contrat::Pages::du_jour(&ent),
                };
                documents::fabrique::ecrire_pdf(&documents::contrat::description(ctx, std::slice::from_ref(p), &[modele], &ent, &[], &[], tant)?, &chemin)?;
                marquer(&chemin, aujourdhui)?;
                for i in 0..pages_pdf(&chemin)? {
                    pages.push(Page { categorie: CategorieDeDocument::Contrats, cle: cle.clone(), tri: Some((le_mois, None)), source: chemin.clone(), numero: i });
                }
            }
        }
    }

    // 3. Les certificats Conges Spectacles partis, a leurs N CE, ecrits dans la paie a leur depart.
    if categories.contains(&CategorieDeDocument::CertificatsCs) && ecrit {
        let (pour_cs, avert) = certificats_dus(ctx, &paies)?;
        d.avertissements.extend(avert.into_iter().map(|a| format!("{} : {}", lib, a)));
        // Au meme rang que `paies` : une paie mise de cote (`charger`) n'y est pas.
        let se_lit = |v: &engagement::etats::Valide| !matches!(v.paie_ecrite(&ctx.racine, le_mois), Err(e) if e.refuse_un_chapitre());
        let ecrits = engagement::etats::numeros_des_documents(ctx, le_mois, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?, &se_lit)?;
        let trouve = |cle: &IdSalarie, debut: socle::date::Jour| pour_cs.iter().find(|(c, de, _)| c == cle && *de == debut).and_then(|(_, _, v)| v.as_ref());
        // Chaque certificat parti, et tous les N CE de l'archive du mois.
        let mut tous: Vec<NumeroDeCertificat> = Vec::new();
        let mut paires: Vec<(IdSalarie, Vec<(&ContratDuCertificat, NumeroDeCertificat)>)> = Vec::new();
        for (i, p) in paies.iter().enumerate() {
            let cle = cle_de(p);
            let (Some(pc), Some(n)) = (trouve(&cle, p.engagement.contrat().debut()), ecrits.get(i).and_then(|e| e.premier_ce)) else { continue };
            let combien = conges_spectacles::decouper(pc)?.len();
            tous.extend(n.suite().take(combien));
            if cles.contains(&cle) {
                match paires.iter_mut().find(|(c, _)| *c == cle) {
                    Some((_, v)) => v.push((pc, n)),
                    None => paires.push((cle.clone(), vec![(pc, n)])),
                }
            }
        }
        tous.sort_unstable();
        paires.sort_by(|a, b| a.0.cmp(&b.0));
        // Les certificats remis sont dans `CertificatsCS_<Mois>.pdf`, un par page, dans l'ordre de leurs N CE
        // (`depart::fabriquer_documents`) ; la page porte le nom du salarie, sinon le fichier ne dit pas ce que les paies
        // disent, et rien ne se joint. Comme les bulletins : la page meme, jamais un certificat reimprime (regle 4).
        let nom_archive = NomDeFichier::lire(&crate::gestes::depart::archive_du_mois(SorteDePieceProduite::CertificatsCs, &etiq, ".pdf"))?;
        let textes = match sorties.fichier(documents::PieceDuMois::CertificatsCs.dossier(), &nom_archive)? {
            Some(archive) => Some((texte_pdf(&archive)?, archive)),
            None => None,
        };
        match textes {
            None if !paires.is_empty() => d.refus.push(format!(
                "{} : certificats Congés Spectacles non joints — {} n'est pas dans {}/, et un certificat remis ne se réimprime pas.",
                lib,
                nom_archive,
                documents::PieceDuMois::CertificatsCs.dossier().chemin(le_mois)
            )),
            Some((t, _)) if !paires.is_empty() && t.len() != tous.len() => d.refus.push(format!(
                "{} : certificats Congés Spectacles non joints — {} a {}, les paies en attendent {}. Le fichier ne dit pas ce que les paies disent : rien n'est joint à sa place.",
                lib,
                nom_archive,
                socle::ecran::compte(t.len(), "page", "pages"),
                tous.len()
            )),
            Some((t, archive)) => {
                for (cle, siens) in &paires {
                    let (pc, _) = siens.first().ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un salarié sans certificat dans la liste des certificats.")))?;
                    let nom = pc.salarie.nom.ecrite(&pc.salarie, droit::fiche::CaseSalarie::Nom)?.to_string();
                    let mut ses_pages: Vec<usize> = Vec::new();
                    let mut etrangeres: Vec<NumeroDeCertificat> = Vec::new();
                    for (pc, n) in siens {
                        for x in n.suite().take(conges_spectacles::decouper(pc)?.len()) {
                            let page = tous.iter().position(|y| *y == x);
                            if let Some(page) = page.filter(|&i| t.get(i).is_some_and(|p| sans_accents(p).contains(&sans_accents(&nom)))) {
                                ses_pages.push(page);
                            } else {
                                etrangeres.push(x);
                            }
                        }
                    }
                    if !etrangeres.is_empty() {
                        d.refus.push(format!(
                            "{}, {} : certificats Congés Spectacles non joints — dans {}, la page du N° CE {} ne porte pas son nom. Le fichier ne dit pas ce que les paies disent : rien n'est joint à sa place.",
                            lib,
                            cle,
                            nom_archive,
                            etrangeres.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")
                        ));
                        continue;
                    }
                    for page in ses_pages {
                        pages.push(Page { categorie: CategorieDeDocument::CertificatsCs, cle: cle.clone(), tri: Some((le_mois, None)), source: archive.clone(), numero: page });
                    }
                }
            }
            None => {}
        }
    }

    // 4. Ce qui se prend tel quel : contrats signes, AER, documents de fin.
    for cle in &cles_des_siennes {
        if categories.contains(&CategorieDeDocument::ContratsSignes) {
            // Le contrat signe hors du logiciel (`engagement::signe_ailleurs`) : le PDF que la compagnie a depose dans son
            // dossier (`signature::contrat_signe_depose`), une fois sur la periode.
            for p in siennes.iter().map(|i| &paies[*i]).filter(|p| cle_de(p) == *cle) {
                if !engagement::signe_ailleurs(&ctx.lu, &p.engagement)? {
                    continue;
                }
                for f in crate::gestes::signature::contrat_signe_depose(&ctx.racine, cle, p.engagement.contrat().debut())? {
                    if !d.deposes_vus.insert(f.clone()) {
                        continue;
                    }
                    for i in 0..pages_pdf(&f)? {
                        pages.push(Page { categorie: CategorieDeDocument::ContratsSignes, cle: cle.clone(), tri: Some((le_mois, None)), source: f.clone(), numero: i });
                    }
                }
            }
        }
        if categories.contains(&CategorieDeDocument::ContratsSignes) {
            for nom in contrats_signes_de(&sorties, cle)? {
                let f = sorties.fichier_liste(documents::PieceDuMois::Contrat.dossier(), &nom)?;
                let nom = nom.texte();
                // Le contrat signe est pris tel quel ; ses numeros, eux, se CONFRONTENT a ceux du
                // mois ecrit.
                let portes: std::collections::BTreeSet<NumeroContrat> = numeros_de_contrat(&nom)?.into_iter().collect();
                let connus: std::collections::BTreeSet<NumeroContrat> = siennes
                    .iter()
                    .map(|i| &paies[*i])
                    .filter(|p| cle_de(p) == *cle)
                    .filter_map(|p| p.engagement.numero.clone())
                    .collect();
                let hors: Vec<&NumeroContrat> = portes.difference(&connus).collect();
                if ecrit && !hors.is_empty() {
                    d.avertissements.push(format!(
                        "{}, {} : le contrat signé {} porte {}, que le mois écrit ne connaît pas (bulletins et DSN : {}). Il est au dossier tel qu'il a été signé ; l'écart est à regarder.",
                        lib,
                        cle,
                        nom,
                        hors.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
                        if connus.is_empty() { "aucun".to_string() } else { connus.iter().map(NumeroContrat::as_str).collect::<Vec<_>>().join(", ") }
                    ));
                }
                for i in 0..pages_pdf(&f)? {
                    pages.push(Page { categorie: CategorieDeDocument::ContratsSignes, cle: cle.clone(), tri: Some((le_mois, None)), source: f.clone(), numero: i });
                }
            }
        }
        if categories.contains(&CategorieDeDocument::Attestations) {
            let aer = documents::PieceDuMois::Aer;
            if let Some(f) = sorties.fichier(aer.dossier(), &envois::envoi::nom_de_la_piece(aer, cle, &etiq)?)? {
                for i in 0..pages_pdf(&f)? {
                    pages.push(Page { categorie: CategorieDeDocument::Attestations, cle: cle.clone(), tri: Some((le_mois, None)), source: f.clone(), numero: i });
                }
            }
        }
        if categories.contains(&CategorieDeDocument::DocumentsFin) {
            for piece in [documents::PieceDuMois::CertificatDeTravail, documents::PieceDuMois::RecuSoldeToutCompte, documents::PieceDuMois::AttestationDeStage] {
                let debut = format!("{}{}_", piece.sorte().prefixe(), cle);
                for nom in noms_commencant_finissant(&sorties, piece.dossier(), &debut, ".pdf")? {
                    let f = sorties.fichier_liste(piece.dossier(), &nom)?;
                    for i in 0..pages_pdf(&f)? {
                        pages.push(Page { categorie: CategorieDeDocument::DocumentsFin, cle: cle.clone(), tri: Some((le_mois, None)), source: f.clone(), numero: i });
                    }
                }
            }
        }
    }
    Ok(pages)
}

/// Sans accent, en majuscules.
fn sans_accents(t: &str) -> String {
    socle::texte::sans_accent(t).to_uppercase()
}

/// `signatures` : les courriels de signature d'un salarie sur la periode, la preuve de ses contrats
/// signes. Ils vont dans le ZIP, pas dans un PDF.
fn signatures(ctx: &Contexte, cle: &IdSalarie, p: &PeriodeDemandee) -> R<Vec<PathBuf>> {
    let mut out = Vec::new();
    for mois in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))? {
        if !p.contient(mois) {
            continue;
        }
        let (sorties, d) = (SortiesDuMois::du_mois(&ctx.racine, mois)?, documents::PieceDuMois::Signature.dossier());
        for n in noms_commencant_finissant(&sorties, d, &format!("{}{}_", SorteDePieceProduite::Signature.prefixe(), cle), ".eml")? {
            out.push(sorties.fichier_liste(d, &n)?);
        }
    }
    Ok(out)
}

/// Les pages des bulletins de paie que l'import a repris (les paies versees des engagements importes, colonne `bulletin` : le fichier de
/// sa copie dans `historique/bulletins/` et la page) : rattachees par la cle du salarie, datees du debut de la paie,
/// dans la periode par le mois de la paie. Une copie qui manque se dit ; rien d'autre ne se devine.
fn pages_importees<E>(ctx: &Contexte, cles: &HashSet<IdSalarie>, p: &PeriodeDemandee, d: &mut Dossier<E>) -> R<Vec<Page>> {
    let lignes = engagement::importe::paies_lues(&ctx.lu)?;
    let dossier = import::mois::dossier_des_bulletins(&ctx.racine);
    let (mut pages, mut manquent): (Vec<Page>, Vec<NomDeFichier>) = (Vec::new(), Vec::new());
    for x in lignes {
        let Some(b) = &x.paie.bulletin else { continue };
        let cle = x.salarie.clone();
        let (mois, fichier) = (x.mois, b.fichier.clone());
        let page = b.page;
        if page < 1 {
            continue;
        }
        if !cles.contains(&cle) || !p.contient(mois) {
            continue;
        }
        let source = dossier.join(&fichier);
        if !source.is_file() {
            if !manquent.contains(&fichier) {
                manquent.push(fichier);
            }
            continue;
        }
        // L'ordre de lecture : le debut de la paie ; une paie qui ne le dit pas se lit au debut de son mois.
        let jour = match x.paie.periode {
            Some(o) => o.debut(),
            None => mois.premier_jour(),
        };
        let tri = Some((jour.mois_civil(), Some(jour)));
        pages.push(Page { categorie: CategorieDeDocument::Bulletins, cle, tri, source, numero: page as usize - 1 });
    }
    if !manquent.is_empty() {
        d.avertissements.push(format!(
            "Bulletins repris à l'import dont la copie n'est plus dans historique/bulletins/, laissés hors du dossier : {}.",
            manquent.iter().map(NomDeFichier::texte).collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(pages)
}

// ------------------------------------------------------------------ l'assemblage

/// Un PDF des pages donnees, dans l'ordre, dedoublonne, le logo une fois. Le
/// dedoublonnage lit le TEXTE des pages (un appel par fichier).
fn assembler(pages: &[&Page]) -> R<Option<Vec<u8>>> {
    if pages.is_empty() {
        return Ok(None);
    }
    let mut textes: HashMap<&Path, Vec<String>> = HashMap::new();
    let mut vues: HashSet<String> = HashSet::new();
    let mut retenues: Vec<&Page> = Vec::new();
    for pg in pages {
        if !textes.contains_key(pg.source.as_path()) {
            textes.insert(pg.source.as_path(), texte_pdf(&pg.source)?);
        }
        let texte = textes[pg.source.as_path()].get(pg.numero).cloned().ok_or_else(|| erreur(Classe::Manque, socle::fichiers::trop_courte(&format!("la page {} de {}", pg.numero + 1, pg.source.display()))))?;
        // Une page sans texte (un scan) ne se compare pas : elle se garde.
        if !texte.trim().is_empty() && !vues.insert(texte) {
            continue;
        }
        retenues.push(pg);
    }
    if retenues.is_empty() {
        return Ok(None);
    }
    // Les pages qui se suivent dans un meme fichier ne font qu'une piece.
    let mut pieces: Vec<(PathBuf, Option<Vec<usize>>)> = Vec::new();
    for pg in retenues {
        match pieces.last_mut() {
            Some((source, Some(liste))) if *source == pg.source => liste.push(pg.numero),
            _ => pieces.push((pg.source.clone(), Some(vec![pg.numero]))),
        }
    }
    Ok(Some(fusion_pieces(&pieces)?))
}

// ------------------------------------------------------------------ l'ecriture

/// Un fichier du ZIP : son nom, son contenu, sa date locale (DOS), ses droits.
pub(crate) struct Entree {
    pub(crate) nom: String,
    pub(crate) octets: Vec<u8>,
    pub(crate) date: u16,
    pub(crate) heure: u16,
    pub(crate) attributs: u32,
}

/// La date et l'heure locales (Paris) au format DOS, a partir de secondes unix.
fn horodatage_dos(t: socle::paris::Moment) -> (u16, u16) {
    // Le format DOS commence le 01/01/1980 : un instant d'avant s'y ecrit.
    match socle::paris::ecrit::dos(t) {
        Some(d) => d,
        None => ((1 << 5) | 1, 0),
    }
}

/// Deflate, CRC-32, cree sous Unix.
pub(crate) fn zip(entrees: &[Entree]) -> R<Vec<u8>> {
    use flate2::write::DeflateEncoder;
    use flate2::{Compression, Crc};
    use std::io::Write;

    let u16_ = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let u32_ = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    let mut z: Vec<u8> = Vec::new();
    let mut repertoire: Vec<u8> = Vec::new();
    for e in entrees {
        let mut crc = Crc::new();
        crc.update(&e.octets);
        let somme = crc.sum();
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&e.octets).map_err(|x| erreur(Classe::Disque, x.to_string()))?;
        let comprime = enc.finish().map_err(|x| erreur(Classe::Disque, x.to_string()))?;
        let nom = e.nom.as_bytes();
        let drapeau: u16 = if e.nom.is_ascii() { 0 } else { 0x800 };
        let debut = z.len() as u32;
        u32_(&mut z, 0x0403_4b50);
        u16_(&mut z, 20);
        u16_(&mut z, drapeau);
        u16_(&mut z, 8);
        u16_(&mut z, e.heure);
        u16_(&mut z, e.date);
        u32_(&mut z, somme);
        u32_(&mut z, comprime.len() as u32);
        u32_(&mut z, e.octets.len() as u32);
        u16_(&mut z, nom.len() as u16);
        u16_(&mut z, 0);
        z.extend_from_slice(nom);
        z.extend_from_slice(&comprime);
        u32_(&mut repertoire, 0x0201_4b50);
        u16_(&mut repertoire, 20 | (3 << 8));
        u16_(&mut repertoire, 20);
        u16_(&mut repertoire, drapeau);
        u16_(&mut repertoire, 8);
        u16_(&mut repertoire, e.heure);
        u16_(&mut repertoire, e.date);
        u32_(&mut repertoire, somme);
        u32_(&mut repertoire, comprime.len() as u32);
        u32_(&mut repertoire, e.octets.len() as u32);
        u16_(&mut repertoire, nom.len() as u16);
        u16_(&mut repertoire, 0);
        u16_(&mut repertoire, 0);
        u16_(&mut repertoire, 0);
        u16_(&mut repertoire, 0);
        u32_(&mut repertoire, e.attributs);
        u32_(&mut repertoire, debut);
        repertoire.extend_from_slice(nom);
    }
    let debut_repertoire = z.len() as u32;
    z.extend_from_slice(&repertoire);
    u32_(&mut z, 0x0605_4b50);
    u16_(&mut z, 0);
    u16_(&mut z, 0);
    u16_(&mut z, entrees.len() as u16);
    u16_(&mut z, entrees.len() as u16);
    u32_(&mut z, repertoire.len() as u32);
    u32_(&mut z, debut_repertoire);
    u16_(&mut z, 0);
    Ok(z)
}

/// `z.writestr(nom, octets)`.
pub(crate) fn entree_ecrite(nom: String, octets: Vec<u8>) -> Entree {
    let (date, heure) = horodatage_dos(socle::temps::secondes());
    Entree { nom, octets, date, heure, attributs: 0o600 << 16 }
}

/// Le fichier, date de l'instant ou le zip s'ecrit (le temps du moteur, comme tout ce qu'il ecrit : deux rejeux ecrivent le
/// meme zip), avec ses droits.
pub(crate) fn entree_fichier(f: &Path, nom: String) -> R<Entree> {
    let octets = disque::fichiers::octets(f).map_err(|e| socle::echec::du_disque(&f, &e).reclasser(Classe::Disque))?;
    let meta = std::fs::metadata(f).map_err(|e| socle::echec::du_disque(&f, &e).reclasser(Classe::Disque))?;
    Ok(entree_lue(nom, octets, &meta))
}

/// Un fichier du stock tel qu'il est sur le disque (`engagement::stock::TelQuel`), comme `entree_fichier`.
pub(crate) fn entree_tel_quel(t: engagement::stock::TelQuel) -> Entree {
    entree_lue(t.nom, t.octets, &t.meta)
}

fn entree_lue(nom: String, octets: Vec<u8>, meta: &std::fs::Metadata) -> Entree {
    let (date, heure) = horodatage_dos(socle::temps::secondes());
    Entree { nom, octets, date, heure, attributs: (mode(meta) & 0xFFFF) << 16 }
}

/// `st_mode` d'un fichier du zip. Sous Windows, il se deduit de l'attribut lecture seule : `0o100444`, sinon
/// `0o100666`.
#[cfg(unix)]
fn mode(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::MetadataExt;
    meta.mode()
}

#[cfg(not(unix))]
fn mode(meta: &std::fs::Metadata) -> u32 {
    if meta.permissions().readonly() { 0o100444 } else { 0o100666 }
}

fn ecrire_octets(chemin: &Path, octets: &[u8]) -> R<()> {
    std::fs::write(chemin, octets).map_err(|e| erreur(Classe::Disque, socle::fichiers::ecriture_impossible(&e, chemin)))
}

/// `{cle: {categorie: octets}}`, dans l'ordre ou les cles et les categories sont apparues.
type Contenus = Vec<(IdSalarie, Vec<(CategorieDeDocument, Vec<u8>)>)>;

/// Un dossier d'une seule categorie n'est fait que de ceux qui en ont des pages : sinon, un defaut.
fn sans_pages() -> Echec {
    erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Le dossier d'une catégorie n'a pas les pages de cette catégorie."))
}

fn contenu_de<'a>(contenus: &'a Contenus, cle: &IdSalarie) -> Option<&'a Vec<(CategorieDeDocument, Vec<u8>)>> {
    contenus.iter().find(|(c, _)| c == cle).map(|(_, v)| v)
}

/// Ecrit le dossier d'un salarie (un fichier par categorie, ou un seul PDF) et rend son chemin.
fn ecrire_un(dossier: &Path, cle: &IdSalarie, contenus: &[(CategorieDeDocument, Vec<u8>)], preuves: &[PathBuf], cats: &[CategorieDeDocument], p: &PeriodeDemandee, un_seul: bool) -> R<PathBuf> {
    let base = format!("{}{}_{}", SorteDePieceProduite::Dossier.prefixe(), nom_salarie(cle.as_str()), nom_de_la_periode(p));
    if un_seul && !(cats == [CategorieDeDocument::ContratsSignes] && !preuves.is_empty()) {
        let cat = cats[0];
        let chemin = dossier.join(format!("{}_{}.pdf", base, nom_de(cat)));
        let octets = contenus.iter().find(|(c, _)| *c == cat).map(|(_, o)| o.as_slice()).ok_or_else(sans_pages)?;
        ecrire_octets(&chemin, octets)?;
        return Ok(chemin);
    }
    let chemin = dossier.join(format!("{}.zip", base));
    let mut entrees = Vec::new();
    for (i, (cat, octets)) in CategorieDeDocument::TOUTES.iter().filter_map(|c| contenus.iter().find(|(x, _)| x == c)).enumerate() {
        entrees.push(entree_ecrite(format!("{}-{}.pdf", i + 1, nom_de(*cat)), octets.clone()));
    }
    for f in preuves {
        entrees.push(entree_fichier(f, format!("preuves-de-signature/{}", NomDeFichier::du(f)?))?);
    }
    ecrire_octets(&chemin, &zip(&entrees)?)?;
    Ok(chemin)
}

/// TOUS LES SALARIES DANS UN SEUL ZIP, un dossier par salarie (Leandre, 13/12/2026 : « quand on telecharge tous les
/// dossiers il y a bien un dossier par salarie ») : dans le sien, ses documents (un PDF par categorie) et les preuves de
/// ses signatures.
fn ecrire_ensemble(dossier: &Path, salaries: &[IdSalarie], contenus: &Contenus, preuves: &[(IdSalarie, Vec<PathBuf>)], p: &PeriodeDemandee) -> R<PathBuf> {
    let chemin = dossier.join(format!("{}{}.zip", SorteDePieceProduite::Dossiers.prefixe(), nom_de_la_periode(p)));
    let mut entrees = Vec::new();
    for cle in salaries {
        let siens: Vec<&(CategorieDeDocument, Vec<u8>)> = contenu_de(contenus, cle).into_iter().flatten().collect();
        let sous = nom_salarie(cle.as_str());
        for (i, (cat, octets)) in CategorieDeDocument::TOUTES.iter().filter_map(|c| siens.iter().find(|(x, _)| x == c)).enumerate() {
            entrees.push(entree_ecrite(format!("{}/{}-{}.pdf", sous, i + 1, nom_de(*cat)), octets.clone()));
        }
        for f in preuves.iter().filter(|(c, _)| c == cle).flat_map(|(_, l)| l) {
            entrees.push(entree_fichier(f, format!("{}/preuves-de-signature/{}", sous, NomDeFichier::du(f)?))?);
        }
    }
    ecrire_octets(&chemin, &zip(&entrees)?)?;
    Ok(chemin)
}

// ------------------------------------------------------------------ la route

/// Le dossier construit (et ecrit, sauf `apercu`). L'envoi (`archives`, `dossier-envoyer`)
/// en a besoin tel quel : ses salaries, ses fichiers, ses pages.
pub(crate) fn construire<E: RangementDuDossier>(ctx: &Contexte, demande: &DemandeDeDossier) -> R<Dossier<E>> {
    let ecrire = demande.apercu != Some(true);
    let p = demande.periode;
    // Le jour reel de Paris, pas `ctx.aujourdhui`.
    let aujourdhui = socle::temps::jour_de_paris();
    // Les categories dites, dans l'ordre de la liste.
    let cats: Vec<CategorieDeDocument> = CategorieDeDocument::TOUTES.iter().copied().filter(|c| demande.categories.iter().any(|d| d == c)).collect();
    let absents: Vec<&str> = demande.salaries.iter().filter(|s| !ctx.salaries.contains_key(*s)).map(IdSalarie::as_str).collect();
    if !absents.is_empty() {
        return Err(erreur_operation(format!("Salarié inconnu : {} (les clés de config/salaries.json).", absents.join(", "))));
    }
    let cles: Vec<IdSalarie> = demande.salaries.iter().cloned().collect();
    let mut d = Dossier {
        salaries: Vec::new(),
        categories: cats.clone(),
        periode: libelle_de(&p),
        ecrit: E::rien(),
        pages: Ordonnee::default(),
        avertissements: Vec::new(),
        refus: Vec::new(),
        deposes_vus: HashSet::new(),
    };

    let racine_tmp = Temporaire::nouveau_dans(&disque::fichiers::dossier_temporaire(), "puppetpaie-dossier")?;
    let tmp = racine_tmp.0.as_path();
    let ensemble_cles: HashSet<IdSalarie> = cles.iter().cloned().collect();
    let ensemble_cats: HashSet<CategorieDeDocument> = cats.iter().copied().collect();
    let mut pages: Vec<Page> = Vec::new();
    let mut contrats_vus: HashSet<(IdSalarie, NumeroContrat)> = HashSet::new();
    let mut attente: HashMap<socle::mois::Annee, engagement::numeros::NumeroDeBulletin> = HashMap::new();
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    for m in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))? {
        if p.contient(m) {
            pages.extend(mois_puppetpaie(ctx, compagnie, m, &ensemble_cles, &ensemble_cats, tmp, &mut d, &aujourdhui, &mut contrats_vus, &mut attente)?);
        }
    }
    // Les bulletins repris a l'import : la page meme, copiee dans `historique/bulletins/`. Un engagement importe n'a
    // aucun document d'ici : sa page est la seule, meme dans un mois que la saisie touche aussi.
    if ensemble_cats.contains(&CategorieDeDocument::Bulletins) {
        pages.extend(pages_importees(ctx, &ensemble_cles, &p, &mut d)?);
    }
    if cats.contains(&CategorieDeDocument::Recapitulatif) {
        let journal = envois::journal::lu(&ctx.racine)?;
        let porteurs = compagnie::etat_dsn::porteurs_des_corrections(ctx, &journal, p.dernier_mois())?;
        let mut recaps = Recapitulatifs::nouveau(ctx, p, journal.departs, porteurs);
        for cle in &cles {
            if let Some(r) = recaps.pdf(cle, tmp)? {
                for i in 0..pages_pdf(&r)? {
                    pages.push(Page { categorie: CategorieDeDocument::Recapitulatif, cle: cle.clone(), tri: None, source: r.clone(), numero: i });
                }
            }
        }
        d.avertissements.extend(recaps.mis_de_cote());
    }

    // Par salarie, par categorie, dans l'ordre de lecture.
    pages.sort_by(|a, b| (&a.cle, a.categorie, &a.tri).cmp(&(&b.cle, b.categorie, &b.tri)));
    let mut par: Vec<(IdSalarie, Vec<(CategorieDeDocument, Vec<&Page>)>)> = Vec::new();
    for pg in &pages {
        let i = match par.iter().position(|(c, _)| *c == pg.cle) {
            Some(i) => i,
            None => {
                par.push((pg.cle.clone(), Vec::new()));
                par.len() - 1
            }
        };
        let cats_du_salarie = &mut par[i].1;
        match cats_du_salarie.iter_mut().find(|(c, _)| *c == pg.categorie) {
            Some((_, v)) => v.push(pg),
            None => cats_du_salarie.push((pg.categorie, vec![pg])),
        }
    }
    let preuves: Vec<(IdSalarie, Vec<PathBuf>)> =if cats.contains(&CategorieDeDocument::ContratsSignes) { par.iter().map(|(c, _)| Ok((c.clone(), signatures(ctx, c, &p)?))).collect::<R<Vec<_>>>()? } else { Vec::new() };
    d.salaries = cles.iter().filter(|c| par.iter().any(|(x, _)| x == *c)).cloned().collect();
    // Un salarie coche sans document sur la periode ne part pas : on le dit, pour qu'il ne disparaisse pas en silence.
    let sans_document: Vec<String> = cles.iter().filter(|c| !d.salaries.contains(*c)).map(|c| ctx.nomme(c)).collect();
    if !d.salaries.is_empty() && !sans_document.is_empty() {
        d.avertissements.push(format!("Aucun document sur la période pour {}.", sans_document.join(", ")));
    }
    if d.salaries.is_empty() {
        // `AucunDocument` : une reponse, pas un incident.
        return Err(erreur(Classe::AucunDocument, socle::mots!(
            "Aucun document sur la période ({}) pour {}.",
            libelle_de(&p),
            cles.iter().map(|c| ctx.nomme(c)).collect::<Vec<_>>().join(", ")
        )));
    }

    let mut contenus: Contenus = Vec::new();
    for cle in &d.salaries {
        let Some((_, cats_du_salarie)) = par.iter().find(|(c, _)| c == cle) else { continue };
        for (cat, siennes) in cats_du_salarie {
            if let Some(octets) = assembler(siennes)? {
                let n = compter(&octets)?;
                match contenus.iter_mut().find(|(c, _)| c == cle) {
                    Some((_, v)) => match v.iter_mut().find(|(x, _)| x == cat) {
                        Some(e) => e.1 = octets,
                        None => v.push((*cat, octets)),
                    },
                    None => contenus.push((cle.clone(), vec![(*cat, octets)])),
                }
                *d.pages.entree(cle.as_str(), Ordonnee::default).entree(cat.texte(), || n) = n;
            }
        }
    }
    if !ecrire {
        return Ok(d);
    }
    let dossier = documents::DossierHorsDuMois::DossiersDeSalaries.sous(&ctx.racine);
    std::fs::create_dir_all(&dossier).map_err(|e| erreur(Classe::Disque, socle::fichiers::ecriture_impossible(&e, &dossier)))?;
    d.ecrit = E::ecrire(&dossier, &d.salaries, &contenus, &preuves, &cats, &p)?;
    Ok(d)
}
