//! `importation-apercu` sur la boite aux lettres `import/`.
//! RIEN N'EST ECRIT.
//!
//! 1. Le tri (`import::tri`) : chaque fichier recoit sa sorte, par le contenu.
//! 2. Les DSN et AEM trouvees, ou qu'elles soient (sous-dossier, zip), sont copiees dans un dossier de travail
//!    (temporaire, efface avant de rendre) et passent par `crate::import::apercu_lu`, qui lit leurs
//!    sous-dossiers `DSN/` et `AEM_EDI/` -- celles d'une autre entreprise exceptees : devant le Siren de
//!    la compagnie (`importation::siren_de_reference`, etape 3), elles prennent le sort `autre_entreprise` et rien n'en est lu.
//! 3. Les bulletins (`bulletin_lu`), page par page, completent cet apercu : les fiches qu'ils creent (salaries par NIR,
//!    spectacles par numero d'objet avec leur titre, l'entreprise) et leurs ecarts avec les fiches existantes (signales,
//!    jamais appliques) ; un contrat atteste par bulletin (`atteste_par: "bulletin"`), que le registre de l'import retient s'il
//!    n'est pas deja atteste (`import::attestes`) ; la paie, rapprochee des paies versees des engagements importes et des
//!    DSN par (NIR, debut, fin).
//!
//! LE BULLETIN FAIT FOI : une paie deja declaree est COMPLETEE par le bulletin (cotisations par
//! part, cout employeur, lignes, dates, titre...) et, sur le brut, le net imposable, le net a payer et le PAS, c'est
//! le montant du bulletin qui s'ecrit ; l'ecart est note dans le compte rendu. Une paie qu'aucune DSN ne declare est
//! nouvelle : `contrat` = le numero que le bulletin imprime (`CleDePaieVersee::Bulletin`, CoolPaie), sinon sa copie (et
//! la page, s'il en a plusieurs : `CleDePaieVersee::Copie`), `mois` = le mois de la fin de periode du bulletin.
//!
//! CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS (`engagement::etats::IdentiteDePaie::payee_par`) : une paie de DSN, un
//! bulletin, du salarie d'un engagement valide ici dont la periode chevauche ce que cet engagement a paye le mois (le
//! numero du contrat, quand la piece ne dit pas ses dates) ne se reprennent pas ; la piece est « deja saisi », et le
//! compte rendu le dit une fois par mois et par salarie (`engagement::etats::phrase_deja_payee_ici`). Un bulletin qui
//! chevauche une paie declaree a completer (une DSN de l'apercu ou une paie importee que ce logiciel ne paie pas) la
//! complete, quel que soit l'ordre de la saisie et de l'import.
//!
//! RIEN NE SE DEVINE (regle 1). Une page n'est pas reprise quand : elle n'a pas de texte, le rang d'en-tetes de son
//! tableau ne se trouve pas, elle se lit de deux facons, ce qui l'identifie ne se lit pas (le lecteur), son NIR ne se lit pas ou contredit sa cle, son
//! Siren n'est pas celui de la compagnie (« bulletin d'une autre entreprise », laisse expres : `autre_entreprise`), plusieurs paies declarees pourraient
//! etre la sienne, ou un autre bulletin donne d'autres montants pour la meme paie. LE BULLETIN FAIT FOI : une
//! page qui se contredit elle-meme (`incohérent : ...` du lecteur : le brut n'est pas la somme des lignes, le net ne
//! se retrouve pas -- un centime sur le net avant impot chez CoolPaie) est REPRISE avec les montants qu'elle imprime,
//! et l'incoherence est un avertissement du compte rendu. Un libelle de ligne inconnu de la table n'empeche pas la
//! reprise : la ligne est gardee telle quelle, sans compteur, et le sort le dit.
//!
//! LES NOMS DE FICHIER NE PORTENT RIEN DE PERSONNEL. Ce que l'import ecrit nomme chaque fichier par sa COPIE dans
//! `historique/bulletins/` : `<16 premiers caracteres de l'empreinte SHA-256>.<pdf|dsn|txt>` (`nom_copie`) -- le
//! `fichier` d'une paie ou d'un contrat, le `bulletin.fichier`, le `contrat` d'une paie sans numero de bulletin. Le
//! meme nom dans l'apercu et dans l'import (l'apercu des seules copies, `lire_pour_l_import`) : un import se rejoue, un apercu
//! d'apres l'import ne voit rien de neuf. Le compte rendu (`tri`) garde le chemin d'origine, pour l'ecran, et dit la
//! `copie` de chaque fichier repris.
//!
//! LE COMPTE RENDU (`tri`) donne a chaque fichier un sort, et un seul, avec sa raison en une phrase (sans nom ni NIR :
//! la phrase peut partir chez l'editeur) ; un PDF a aussi le sort de chacune de ses pages. Les sorts : `reponse::Sort`.

use droit::fiche::Lue as _;
use socle::echec::Classe;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use import::aem_lu::Formulaire;
use import::bulletin_lu::{self, BulletinLu, Compteurs};
use crate::importation::lecture::{CeQueDitLaPage, LectureDUnFichier, LectureDuDossier, PdfLu, PdfOuvert, SansSonTexte};
use socle::echec::Echec;
use droit::contexte::Contexte;
use droit::natures::NatureDeContrat;
use droit::fiche::{
    CaseDeFiche, CaseSalarie, CaseSpectacle, ChampsEntreprise, ChampsSalarie, ChampsSpectacle, CodeNaf, CodePostal, FauteDeCase, FicheEntrepriseDatee, FicheNommee, FicheSaisie,
    FicheSalarieDatee, FicheSpectacleDatee, MotEcrit, Nir, NomDeCase, NomDeFiche, NumeroObjetSpectacle, Statut, ValeurDeCase,
};
use import::derniere_piece::DernierePiece;
use import::proposee::FicheProposee;
use crate::fiches::SorteDeFiche;
use crate::importation::fiches::{redemandees, verifier_comme_a_l_ecriture};
use droit::emplois::EmploiEngagement;
use socle::date::{Jour, Periode, PeriodeOuverte};
use socle::echec::R;
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::mois::Mois;
use socle::echec::erreur;
use crate::importation::completer as completer;
use import::proposee;
use import::tri::Sorte;
use socle::grandeurs::{Cachets, Heures, Jours, Montant};
use socle::texte::euros;
use import::attestes::{Atteste, BlocDImport, Registre, Reste};
use engagement::importe::{Attestation, CleDePaieVersee, ContratAtteste, ContratLu, PaieLue, PaieVersee};
use engagement::numeros::NumeroContrat;
use droit::catalogue::Catalogues;
use crate::import::{self as ri, ACreer, Apercu, SpectacleDesPieces};
use droit::contexte::IdSalarie;
use engagement::etats::IdentiteDePaie;
use socle::mois::Graphie;
use import::reponse::{
    Attestant, BlocBulletins, BlocPieces, ChampDEcart, DitPar, Ecart, EcartPaie, EtatContrat, EtatFiche, EtatPaie, FicheImportee, FicheNonEcrite, FicheVisee, FichierVu, Importation, InfosPage, NonRepris, NonReprisVu,
    DeuxBulletins, NumerosImprimes, Origine, PageVu, PourLEditeur, Sort, Source, TriVu,
};

/// Ce que l'encart dit d'un import qui laisse des documents : ils restent, et la premiere ouverture d'une version neuve les
/// relit et propose ce qui se lit desormais (`importation::relecture`).
pub const REESSAYER: &str = "Ils restent dans le dossier d'import : quand le logiciel saura les lire, il vous proposera de les reprendre.";

/// Ce qu'un bulletin compte du contrat qu'il atteste : ses heures, ses cachets, ses jours, son brut.
pub(crate) struct Compte {
    heures: Heures,
    cachets: Cachets,
    jours: Jours,
    brut: Montant,
}


/// Le compte rendu d'une page de PDF.
#[derive(Clone)]
struct PageCr {
    page: usize,
    sort: Sort,
    raison: String,
    infos: InfosPage,
    pour_l_editeur: Option<PourLEditeur>,
}

/// CE QUE LA PERSONNE LIT D'UNE PAGE QUE LE LECTEUR DES BULLETINS NE LIT PAS : ce qui manquait au lecteur ne la concerne
/// pas (il part chez l'editeur, `PourLEditeur::Lecteur`), et elle n'a rien a faire : la piece reste dans `import/`.
const PAGE_NON_LUE: &str = "le logiciel ne sait pas lire cette page : elle n'est pas reprise, et reste dans le dossier d'import";
/// Un document dont aucune page ne se lit.
const DOCUMENT_NON_LU: &str = "le logiciel ne sait pas lire ce document : il n'est pas repris, et reste dans le dossier d'import";
/// Le contrat d'un autre logiciel, que le lecteur des contrats reconnait (`import::contrat_lu`) : il n'a pas de paie.
const CONTRAT_D_UN_AUTRE_LOGICIEL: &str = "un contrat de travail : l'import ne lit pas les contrats, seulement les DSN, les AEM, les bulletins et les certificats";

/// Un bulletin lu qui peut etre repris.
#[derive(Clone)]
struct Lu {
    /// Le rang du fichier dans le tri.
    fichier: usize,
    page: usize,
    b: BulletinLu,
    /// Les 13 caracteres du NIR (sans la cle), comme dans les DSN, les AEM et les fiches.
    nir: Nir,
    /// La cle du NIR, quand le bulletin l'imprime.
    cle_nir: Option<droit::fiche::CleNir>,
    /// Le mois de la fin de periode.
    mois: Mois,
    /// Le mois a des engagements saisis (`mois_saisis`).
    mois_saisi: bool,
    compteurs: R<Compteurs>,
    /// Ce que la page dit d'elle-meme qui ne se retrouve pas (`incohérent : ...`) : un avertissement, le bulletin fait foi.
    incoherences: Vec<String>,
}

/// Ce que la lecture d'un dossier rend : l'apercu, le tri (les fichiers sur le disque, a lire avant d'effacer le dossier
/// de travail), et le nom de la copie de chaque fichier repris (par rang dans le tri) ; et la compagnie devant les
/// pieces, sans le choix de la charge : la reference que les pieces et la fiche donnent (`siren_de_reference`) et, quand
/// rien ne tranche, les entreprises que la compagnie doit departager (`a_dire`, vide sinon).
pub(crate) struct DossierLu {
    pub(crate) ap: Apercu,
    pub(crate) tri: import::tri::Tri,
    pub(crate) copies: BTreeMap<usize, NomDeFichier>,
    pub(crate) reference: Option<droit::fiche::Siren>,
    pub(crate) a_dire: BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>,
}

/// `importation-apercu` sur la boite aux lettres `import/` (`crate::import::boite_d_import`) ; avec, quand rien ne dit
/// laquelle des entreprises des pieces est la compagnie, celles qu'elle doit departager (« Importer » le lui demande).
pub(crate) fn apercu_dossier(ctx: &Contexte) -> R<(Importation, BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>)> {
    let dossier = &crate::import::boite_d_import(ctx)?;
    // Ce que l'import ferait des matricules (`importation::matricules`), face a ce qui est parti d'ici (le journal, lu
    // une fois) : chaque ligne, et les fiches neuves dont le matricule ne se poserait pas.
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let (mut ap, matricules, a_dire) = lire_dossier(ctx, dossier, |lu| {
        let m = crate::importation::matricules::prevoir(ctx, &lu.ap, &departs)?;
        Ok((lu.ap, m, lu.a_dire))
    })?;
    matricules.poser(&mut ap.a_creer, &mut ap.a_completer)?;
    ap.reponse.contrats_gagnes = crate::importation::ecrite::contrats_a_l_apercu(ctx, &ap)?;
    let mut r = ap.reponse;
    matricules.montrer(&mut r, &ap.a_creer);
    r.dire_l_apercu();
    r.phrase = socle::phrase!("{}{}", r.phrase, matricules.dire(false));
    Ok((r, a_dire))
}

/// Lit le dossier, et passe ce qui a ete lu a `suite` AVANT d'effacer le dossier de travail (les zip ouverts) : le
/// texte des pages refusees s'y lit encore.
fn lire_dossier<T>(ctx: &Contexte, dossier: &Path, suite: impl FnOnce(DossierLu) -> R<T>) -> R<T> {
    let travail = ri::dossier_de_travail();
    let lire = || apercu_des_pieces(ctx, &travail, lire_les_pieces(ctx, dossier, &travail)?, None);
    match lire().and_then(suite) {
        Ok(t) => disque::fichiers::effacer(&travail).map(|()| t),
        Err(e) => Err(disque::fichiers::effacer_apres(e, &travail)),
    }
}

/// L'IMPORT DU DOSSIER `dossier`, LU UNE FOIS (`lire_les_pieces`). Son compte rendu (`DossierLu`) passe a `copier`, AVANT
/// que le dossier de travail (les zip ouverts) ne s'efface : la copie de ce qu'il reprend et le texte des pages refusees
/// s'y lisent encore ; `copier` rend ce qu'il garde, le dossier des copies et les noms des copies faites ou deja la. Puis l'apercu des seules
/// pieces copiees, telles que leurs copies les donnent (`PiecesLues::des_copies`) : c'est lui qui s'ecrit. `choisie` :
/// l'entreprise des pieces que la compagnie a dite (`importer`), la reference quand ni la fiche ni les pieces n'en donnent
/// une ; `copier` la controle (`import::la_compagnie_dite`) avant d'ecrire.
pub(crate) fn lire_pour_l_import<T>(
    ctx: &Contexte,
    dossier: &Path,
    choisie: Option<&crate::import::EntrepriseChoisie>,
    copier: impl FnOnce(DossierLu) -> R<(T, PathBuf, Vec<NomDeFichier>)>,
) -> R<(T, Apercu)> {
    let travail = ri::dossier_de_travail();
    let lire = || -> R<(T, Apercu)> {
        let p = lire_les_pieces(ctx, dossier, &travail)?;
        let lu = apercu_des_pieces(ctx, &travail, p.clone(), choisie)?;
        let reprises = lu.copies.clone();
        let (t, ou, noms) = copier(lu)?;
        let copiees: BTreeMap<usize, NomDeFichier> = reprises.into_iter().filter(|(_, nom)| noms.contains(nom)).collect();
        let des_copies = p.des_copies(&copiees, &ou);
        // Les DSN et AEM des copies se rangent pour `apercu_lu` a part de celles du dossier.
        let ap = apercu_des_pieces(ctx, &travail.join("copies"), des_copies, choisie)?.ap;
        Ok((t, ap))
    };
    match lire() {
        Ok(x) => disque::fichiers::effacer(&travail).map(|()| x),
        Err(e) => Err(disque::fichiers::effacer_apres(e, &travail)),
    }
}

/// Le nom de la copie d'un fichier dans `historique/bulletins/` : l'empreinte, rien de personnel. `None` pour ce qui ne
/// se reprend pas.
pub(crate) fn nom_copie(f: &import::tri::Fichier) -> R<Option<NomDeFichier>> {
    let ext = match f.sorte {
        Sorte::Dsn => EXTENSION_DSN,
        // `importation::lire_aem` ne lit que les `*.txt`.
        Sorte::Aem => "txt",
        // Une piece en image n'est reprise que lue sur ses mots ranges (`lire_les_pieces`, etape 3).
        Sorte::PdfTexte | Sorte::PdfSansTexte => "pdf",
        Sorte::Autre => match crate::importation::lecture::image_d_une_page(&f.disque)? {
            Some(i) => i.extension(),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    f.empreinte.as_ref().map(|e| NomDeFichier::lire(&format!("{}.{}", e.courte(), ext))).transpose()
}

/// L'extension de la copie d'une DSN (`nom_copie`).
const EXTENSION_DSN: &str = "dsn";

/// L'IMPORT A-T-IL REPRIS UNE DSN ? Sa copie est sous `historique/bulletins/`, nommee par `nom_copie` d'apres la sorte que
/// le tri a lue dans son contenu (`import::tri`) : son nom le dit, sans ouvrir aucun fichier. Aucune tant que le dossier
/// n'existe pas ; un disque qui refuse se dit.
pub(crate) fn une_dsn_reprise(racine: &Path) -> R<bool> {
    let dossier = import::mois::dossier_des_bulletins(racine);
    if !disque::fichiers::existe_lu(&dossier)? {
        return Ok(false);
    }
    let disque = |e: std::io::Error| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque);
    for e in std::fs::read_dir(&dossier).map_err(disque)? {
        if e.map_err(disque)?.path().extension().is_some_and(|x| x == EXTENSION_DSN) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// LE NOM DE LA COPIE D'UNE PIECE LUE : une piece lue a ete hachee au tri, elle a donc sa copie ; sans elle, c'est un
/// defaut du logiciel.
fn copie_lue(f: &import::tri::Fichier) -> R<NomDeFichier> {
    nom_copie(f)?.ok_or_else(|| erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La pièce lue {} n'a pas de copie."), f.chemin)))
}

/// Un texte compare sans casse, sans accents, sans espaces ni ponctuation de bord (`bulletin_lu::jetons`).
pub(crate) fn compare(t: &str) -> String {
    bulletin_lu::jetons(t).concat()
}

/// Le NIR imprime et sa cle, tels que la lecture du bulletin les a lus (`bulletin_lu::Salarie`), ou ce qui le refuse.
pub(crate) fn nir_lu(b: &BulletinLu) -> R<Option<(Nir, Option<droit::fiche::CleNir>)>> {
    let s = &b.salarie;
    if let Some(faute) = &s.faute_nir {
        return Err(faute.clone());
    }
    Ok(s.identite.nir.clone().map(|n| (n, s.cle_nir.clone())))
}

/// Le Siret imprime, tel que la lecture du bulletin l'a lu (`bulletin_lu::Entreprise`), ou ce qui le refuse ; aucun s'il
/// n'est pas imprime.
fn siret_imprime(b: &BulletinLu) -> Option<R<droit::fiche::Siret>> {
    let e = &b.entreprise;
    match (&e.employeur.siret, &e.faute_siret) {
        (_, Some(faute)) => Some(Err(faute.clone())),
        (Some(s), None) => Some(Ok(s.clone())),
        (None, None) => None,
    }
}

/// Le Siret imprime, quand ses chiffres font un Siret : ce que les comparaisons lisent. Ceux qui n'en font pas se disent
/// en faute de la case de la fiche (`fiche_entreprise`).
fn siret_lu(b: &BulletinLu) -> Option<droit::fiche::Siret> {
    b.entreprise.employeur.siret.clone()
}

/// UNE CASE QU'UNE PIECE IMPRIME, lue par la lecture de piece de son type (`d_une_piece`) : hors de sa forme, la case
/// reste vide et sa faute se note (`FauteDeCase`), comme toute valeur d'une piece que le type de sa case refuse.
fn de_la_piece<T>(lue: Option<R<T>>, case: impl Into<CaseDeFiche>, fautes: &mut Vec<FauteDeCase>) -> Option<T> {
    match lue {
        Some(Ok(t)) => Some(t),
        Some(Err(e)) => {
            fautes.push(FauteDeCase { case: case.into(), chemin: None, phrase: e.phrase });
            None
        }
        None => None,
    }
}

/// Une adresse imprimee : les rangs avant le code postal, puis « 99999 Commune ». Sans rang de code postal, rien
/// (on ne devine pas ce qui est la rue et ce qui est la ville).
fn adresse_lue(rangs: &[String]) -> Option<(String, String, String)> {
    // Un rang « 99999 Commune » : cinq chiffres, un blanc, la commune.
    let i = rangs.iter().position(|r| {
        r.char_indices().nth(5).is_some_and(|(i, _)| {
            let (cp, reste) = r.split_at(i);
            cp.len() == 5 && cp.chars().all(|c| c.is_ascii_digit()) && reste.starts_with(' ') && !reste.trim().is_empty()
        })
    })?;
    let rue = rangs[..i].join(", ");
    let (cp, commune) = rangs[i].split_at(5);
    Some((rue, cp.to_string(), commune.trim().to_string()))
}

/// LE COMPTE URSSAF imprime apres « Urssaf : » : ses chiffres, sans espaces. C'est la case que le moteur
/// imprime de `urssaf_compte` sous la meme etiquette (`bulletin.rs`) ; sur les bulletins CoolPaie du poste, la valeur
/// imprimee a cette place est celle du `urssaf_compte` de la fiche (releve du 14/10/2026 sur trois bulletins de 2022 a
/// 2026, valeurs non recopiees) -- une inference pour un autre logiciel. Ce qui n'est pas que des chiffres ne se reprend pas.
fn urssaf_lu(b: &BulletinLu) -> Option<String> {
    let t: String = b.entreprise.urssaf.as_deref()?.chars().filter(|c| !c.is_whitespace()).collect();
    (!t.is_empty() && t.chars().all(|c| c.is_ascii_digit())).then_some(t)
}

/// LES PIECES DU DOSSIER, LUES, avant de savoir de quelle entreprise chacune est (`lire_les_pieces`, etapes 1 et 2) : le
/// tri, ce que chaque DSN et AEM dit de son employeur, et les bulletins et certificats lus page par page. Tout s'y range
/// par le rang du fichier dans le tri.
#[derive(Clone)]
struct PiecesLues {
    tri: import::tri::Tri,
    pieces: Vec<(usize, bool, import::dsn_aem::Employeur)>,
    pages: BTreeMap<usize, Vec<PageCr>>,
    illisibles: BTreeMap<usize, String>,
    /// Les pieces qui se lisent sur leur image et dont les mots ne sont pas ranges : ce que l'import en dit.
    sans_mots: BTreeMap<usize, String>,
    /// Les PDF a texte qui sont le contrat d'un autre logiciel (`SansSonTexte::Contrat`) : ce que l'import en dit.
    contrats: BTreeMap<usize, String>,
    lus: Vec<Lu>,
    certificats: Vec<Attestee>,
    comptes: BTreeMap<usize, PagesDUnFichier>,
}

/// CE QUE LES PAGES D'UN FICHIER LUES COMME DES BULLETINS COMPTENT : combien, celles qui se lisent par logiciel, et du
/// premier au dernier jour qu'elles paient.
#[derive(Clone, Default)]
struct PagesDUnFichier {
    pages: usize,
    par_logiciel: BTreeMap<String, usize>,
    lue: Option<Periode>,
}

impl PagesDUnFichier {
    /// Ce que comptent les pages de tous les fichiers `comptes`.
    fn ensemble<'a>(comptes: impl Iterator<Item = &'a PagesDUnFichier>) -> PagesDUnFichier {
        let mut tout = PagesDUnFichier::default();
        for c in comptes {
            tout.pages += c.pages;
            for (logiciel, n) in &c.par_logiciel {
                *tout.par_logiciel.entry(logiciel.clone()).or_default() += n;
            }
            if let Some(p) = c.lue {
                tout.lue = Some(match tout.lue {
                    Some(t) => t.avec(&p),
                    None => p,
                });
            }
        }
        tout
    }
}

impl PiecesLues {
    /// LES PIECES QUE L'IMPORT A COPIEES (`copiees` : le rang de chacune dans le tri, et le nom de sa copie), telles que
    /// leurs copies les donnent : chacune se lit sous `dossier` (`historique/bulletins/`), hors de toute archive, dans
    /// l'ordre ou ce dossier range leurs noms, et rien d'autre du dossier depose ne compte. Une copie a les octets de sa
    /// piece (son nom est leur empreinte, `nom_copie`) : ce que la lecture de la piece en a tire vaut pour elle.
    fn des_copies(self, copiees: &BTreeMap<usize, NomDeFichier>, dossier: &Path) -> PiecesLues {
        let mut ordre: Vec<(usize, &NomDeFichier)> = copiees.iter().map(|(i, nom)| (*i, nom)).collect();
        ordre.sort_by(|a, b| a.1.texte().cmp(b.1.texte()));
        let rang: HashMap<usize, usize> = ordre.iter().enumerate().map(|(k, (i, _))| (*i, k)).collect();
        let PiecesLues { tri, pieces, pages, illisibles, sans_mots, contrats, lus, certificats, comptes } = self;
        let fichiers = ordre
            .iter()
            .map(|(i, nom)| {
                let mut f = tri.fichiers[*i].clone();
                f.disque = dossier.join(nom.texte());
                f.archive = None;
                f
            })
            .collect();
        let mut pieces: Vec<(usize, bool, import::dsn_aem::Employeur)> = pieces.into_iter().filter_map(|(i, aem, e)| Some((*rang.get(&i)?, aem, e))).collect();
        pieces.sort_by_key(|(k, ..)| *k);
        // Le tri garde l'ordre des pages d'un meme fichier.
        let mut lus: Vec<Lu> = lus.into_iter().filter_map(|l| Some(Lu { fichier: *rang.get(&l.fichier)?, ..l })).collect();
        lus.sort_by_key(|l| l.fichier);
        let mut certificats: Vec<Attestee> = certificats.into_iter().filter_map(|c| Some(Attestee { fichier: *rang.get(&c.fichier)?, ..c })).collect();
        certificats.sort_by_key(|c| c.fichier);
        PiecesLues {
            tri: import::tri::Tri { dossier: dossier.to_path_buf(), fichiers, mises_de_cote: Vec::new() },
            pieces,
            pages: au_rang(pages, &rang),
            illisibles: au_rang(illisibles, &rang),
            sans_mots: au_rang(sans_mots, &rang),
            contrats: au_rang(contrats, &rang),
            lus,
            certificats,
            comptes: au_rang(comptes, &rang),
        }
    }
}

/// Ce que `par_fichier` dit des fichiers que `rang` garde, sous leur rang neuf.
fn au_rang<X>(par_fichier: BTreeMap<usize, X>, rang: &HashMap<usize, usize>) -> BTreeMap<usize, X> {
    par_fichier.into_iter().filter_map(|(i, x)| Some((*rang.get(&i)?, x))).collect()
}

/// LES ENTREPRISES QUE PORTENT LES PIECES DU DOSSIER, pour la compagnie qui doit dire laquelle elle est (`routes::import`,
/// le geste « Importer ») : la reference que l'import prendrait (`import::dsn_aem::siren_de_reference`), et chaque Siren
/// que porte une DSN, une AEM, un bulletin ou un certificat, avec ce qu'une piece en imprime (raison sociale, Siret ; la
/// premiere qui le dit).
fn entreprises_des_pieces(
    fiche: &ChampsEntreprise,
    p: &PiecesLues,
) -> (Option<droit::fiche::Siren>, BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>) {
    use declarations::identite::EmployeurLu;
    let mut dsn: BTreeMap<droit::fiche::Siren, EmployeurLu> = BTreeMap::new();
    let mut autres: BTreeMap<droit::fiche::Siren, EmployeurLu> = BTreeMap::new();
    // Ce qu'une piece dit d'un Siren complete ce qu'une autre en a deja dit, sans le remplacer.
    let ajouter = |table: &mut BTreeMap<droit::fiche::Siren, EmployeurLu>, siren: droit::fiche::Siren, e: &EmployeurLu| {
        let deja = table.entry(siren).or_default();
        if deja.raison_sociale.is_none() {
            deja.raison_sociale = e.raison_sociale.clone();
        }
        if deja.siret.is_none() {
            deja.siret = e.siret.clone();
        }
    };
    for (_, aem, e) in &p.pieces {
        for (siren, lu) in &e.sirens {
            ajouter(if *aem { &mut autres } else { &mut dsn }, siren.clone(), lu);
        }
    }
    for l in &p.lus {
        if let Some(s) = siret_lu(&l.b) {
            ajouter(&mut autres, s.siren(), &l.b.entreprise.employeur);
        }
    }
    for c in &p.certificats {
        if let Some(s) = &c.c.employeur.siret {
            ajouter(&mut autres, s.siren(), &c.c.employeur);
        }
    }
    let cles = |t: &BTreeMap<droit::fiche::Siren, EmployeurLu>| t.keys().cloned().collect::<std::collections::BTreeSet<_>>();
    let reference = import::dsn_aem::siren_de_reference(fiche, &cles(&dsn), &cles(&autres));
    for (siren, e) in autres {
        ajouter(&mut dsn, siren, &e);
    }
    (reference, dsn)
}

/// LES PIECES DU DOSSIER, LUES PAR LA LECTURE DES PIECES (`importation::lecture`, la meme que la page des droits), puis
/// prises pour l'import : ses DSN et ses AEM deposees en fichier, par ce que chacune dit de son employeur ; ses PDF a
/// texte, page par page (les certificats et les AEM qu'ils portent, leurs autres pages comme des bulletins) ; ses scans et
/// ses photos dont les mots sont ranges (`import::lu_sur_image`), page par page, chacune reprise seulement si elle se recoupe
/// (`page_sur_image`).
fn lire_les_pieces(ctx: &Contexte, dossier: &Path, travail: &Path) -> R<PiecesLues> {
    let catalogues = mur::catalogues(&ctx.racine);
    let mots = |f: &import::tri::Fichier| match &f.empreinte {
        Some(e) => import::lu_sur_image::ranges(&ctx.racine, &e.courte()),
        None => Ok(import::lu_sur_image::MotsDeLaPiece::PasLue),
    };
    let LectureDuDossier { tri, fichiers: lus } = crate::importation::lecture::lire(crate::importation::lecture::PourQui::LImport, dossier, travail, &mots, catalogues.as_deref().map_err(Clone::clone))?;

    // 1. Les DSN et AEM : ce que chacune dit de son employeur. Elles ne sont copiees la ou l'import existant
    // les lit qu'apres l'etape 3, et seulement celles de la compagnie.
    let pieces: Vec<(usize, bool, import::dsn_aem::Employeur)> = tri
        .fichiers
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f.sorte {
            Sorte::Dsn => Some(import::dsn_aem::employeur_dsn(&f.disque).map(|e| (i, false, e))),
            Sorte::Aem => Some(import::dsn_aem::employeur_aem(&f.disque).map(|e| (i, true, e))),
            _ => None,
        })
        .collect::<R<_>>()?;

    // 2. Les PDF a texte et les pieces en image, page par page.
    let saisis: HashSet<Mois> = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).and_then(|s| s.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))).map_err(|m| m.reclasser(Classe::Refuse))?.into_iter().collect();
    let mut pages: BTreeMap<usize, Vec<PageCr>> = BTreeMap::new();
    let mut illisibles: BTreeMap<usize, String> = BTreeMap::new();
    let mut sans_mots: BTreeMap<usize, String> = BTreeMap::new();
    let mut contrats: BTreeMap<usize, String> = BTreeMap::new();
    let mut lus_: Vec<Lu> = Vec::new();
    let mut certificats: Vec<Attestee> = Vec::new();
    let mut comptes: BTreeMap<usize, PagesDUnFichier> = BTreeMap::new();
    for (i, (f, lu)) in tri.fichiers.iter().zip(lus).enumerate() {
        // Ce qu'un lecteur refuse se dit sous le nom du fichier depose, pas sous son chemin de travail.
        let illisible = |m: Echec| m.phrase.replace(&*f.disque.to_string_lossy(), f.chemin.texte());
        let image = match lu {
            LectureDUnFichier::Image(image) => image,
            // UN PDF A TEXTE se reprend par son texte. Quand aucune page n'y a le tableau d'un bulletin, la lecture y cherche
            // le contrat d'un autre logiciel : il est dit tel, sans etre lu. L'import ne lit pas une piece a texte sur son
            // image (`PourQui::LImport`) : sinon, ou quand son releve ne se fait pas, il dit ses pages comme son texte les
            // dit, chacune sans tableau, et chacune fait son incident.
            LectureDUnFichier::Texte(PdfLu { sans_son_texte: Some(SansSonTexte::Contrat(_)), .. }) => {
                contrats.insert(i, CONTRAT_D_UN_AUTRE_LOGICIEL.to_string());
                continue;
            }
            LectureDUnFichier::Texte(PdfLu { lu, bulletins, sans_son_texte: None | Some(SansSonTexte::Illisible(_) | SansSonTexte::Image(_)) }) => {
                // Un fichier dont une de ces lectures ne se fait pas n'est pas repris, et le dit.
                let (o, lectures) = match (lu, bulletins) {
                    (_, Err(m)) | (Err(m), _) => {
                        illisibles.insert(i, illisible(m));
                        continue;
                    }
                    (Ok(o), Ok(l)) => (o, l),
                };
                prendre_le_texte(i, f, o, lectures, &saisis, &mut pages, &mut certificats, &mut lus_, comptes.entry(i).or_default());
                continue;
            }
            LectureDUnFichier::Contrat(_) | LectureDUnFichier::Illisible(_) | LectureDUnFichier::Autre => continue,
        };
        // 3. UNE PIECE EN IMAGE (un PDF scanne, une photo) : lue sur ses mots ranges (`import::lu_sur_image`, le geste
        // « Lire les pièces scannées »), sinon elle attend qu'on la lise.
        match image.lues {
            import::lu_sur_image::MotsDeLaPiece::Lus(lues) => prendre_l_image(i, image.pages, lues, &saisis, &mut pages, &mut lus_, comptes.entry(i).or_default()),
            import::lu_sur_image::MotsDeLaPiece::PasLue => {
                sans_mots.insert(i, PAS_ENCORE_LUE.to_string());
            }
            import::lu_sur_image::MotsDeLaPiece::Illisibles => {
                sans_mots.insert(i, MOTS_ILLISIBLES.to_string());
            }
        }
    }
    Ok(PiecesLues { tri, pieces, pages, illisibles, sans_mots, contrats, lus: lus_, certificats, comptes })
}

/// Ce qu'une pièce en image dit tant qu'on ne l'a pas lue : le geste qui la lit (`crate::import`, « Lire les pièces
/// scannées ») est sous le compte rendu.
const PAS_ENCORE_LUE: &str = "pièce scannée, pas encore lue : « Lire les pièces scannées », sous le compte rendu, la lit";

/// LE PDF A TEXTE `i`, PAGE PAR PAGE (`o`, `lectures`) : ses certificats Congés Spectacles, l'AER Cinéma Spectacle qu'il
/// est (un formulaire entier, chaque periode attestee comme une AEM), ses AEM et la notice du formulaire, puis ses autres
/// pages comme des bulletins (`prendre_la_page`).
#[allow(clippy::too_many_arguments)]
fn prendre_le_texte(
    i: usize,
    f: &import::tri::Fichier,
    o: PdfOuvert,
    lectures: Vec<bulletin_lu::Lecture>,
    saisis: &HashSet<Mois>,
    pages: &mut BTreeMap<usize, Vec<PageCr>>,
    certificats: &mut Vec<Attestee>,
    lus: &mut Vec<Lu>,
    compte: &mut PagesDUnFichier,
) {
    let cr = pages.entry(i).or_default();
    let PdfOuvert { certificats: certificats_du_fichier, aem, formulaire } = o;
    let mut pages_certificats: HashSet<usize> = certificats_du_fichier.iter().map(|c| c.page).collect();
    for pc in certificats_du_fichier {
        match pc.resultat {
            Ok(c) => certificats.push(Attestee { fichier: i, c, aem: None }),
            Err((raison, _)) => cr.push(PageCr { page: pc.page, sort: Sort::Incomplet, raison, infos: InfosPage::default(), pour_l_editeur: None }),
        }
    }
    if formulaire.is_some() {
        pages_certificats.extend(1..=f.pages.len());
    }
    // L'AER (`aem` : chaque periode de son cadre 4), le feuillet du GUSO ou les AEM en PDF du fichier (`aem_lu`), et la notice du formulaire.
    for pa in aem {
        if formulaire.is_none() && !pages_certificats.insert(pa.page) {
            continue;
        }
        match pa.lecture {
            import::aem_lu::Lecture::Lue(a) => {
                let c = a.commun();
                certificats.push(Attestee { fichier: i, c, aem: Some(a) });
            }
            import::aem_lu::Lecture::Refusee { sort, raison, .. } => cr.push(PageCr { page: pa.page, sort, raison, infos: InfosPage::default(), pour_l_editeur: None }),
            import::aem_lu::Lecture::Notice if formulaire.is_some() => {}
            import::aem_lu::Lecture::Notice => cr.push(PageCr { page: pa.page, sort: Sort::Annexe, raison: "la notice de l'AEM : rien à reprendre".into(), infos: InfosPage::default(), pour_l_editeur: None }),
        }
    }
    for l in lectures {
        compte.pages += 1;
        match l.resultat {
            Ok(b) => prendre_la_page(i, l.page, b, saisis, cr, lus, compte),
            Err(r) if r.code().non_repris() && r.code() != Sort::SansTexte => {
                cr.push(PageCr { page: l.page, sort: r.code(), raison: PAGE_NON_LUE.to_string(), infos: InfosPage::default(), pour_l_editeur: Some(PourLEditeur::Lecteur(r.raison())) })
            }
            Err(r) => cr.push(PageCr { page: l.page, sort: r.code(), raison: r.raison(), infos: InfosPage::default(), pour_l_editeur: None }),
        }
    }
}

/// LA PIECE EN IMAGE `i`, PAGE PAR PAGE, sur ses mots ranges : chaque page reprise seulement si elle se recoupe
/// (`page_sur_image`), sinon son refus va au compte rendu du fichier.
#[allow(clippy::too_many_arguments)]
fn prendre_l_image(
    i: usize,
    n_pages_de_l_image: usize,
    lues: Vec<crate::importation::lecture::PageSurSonImage>,
    saisis: &HashSet<Mois>,
    pages: &mut BTreeMap<usize, Vec<PageCr>>,
    lus: &mut Vec<Lu>,
    compte: &mut PagesDUnFichier,
) {
    let cr = pages.entry(i).or_default();
    let n_lues = lues.len();
    for (k, p) in lues.into_iter().enumerate() {
        let page = k + 1;
        compte.pages += 1;
        match page_sur_image(p.dit) {
            Ok(b) => prendre_la_page(i, page, b, saisis, cr, lus, compte),
            Err((sort, raison)) => cr.push(PageCr { page, sort, raison, infos: InfosPage::default(), pour_l_editeur: None }),
        }
    }
    // UNE PAGE QUE LA LECTURE N'A PAS RENDUE (la piece en a plus que de pages lues) a sa ligne : rien ne se perd sans le
    // dire. Elle est incomplete, pas « sans texte » : relire la piece ne la rendrait pas, le geste ne la repropose donc pas.
    for page in n_lues + 1..=n_pages_de_l_image {
        compte.pages += 1;
        cr.push(PageCr { page, sort: Sort::Incomplet, raison: PAGE_PAS_LUE.to_string(), infos: InfosPage::default(), pour_l_editeur: None });
    }
}

/// Ce que dit une page d'une piece en image que la lecture n'a pas rendue.
const PAGE_PAS_LUE: &str = "page que la lecture de l'image n'a pas rendue : elle ne compte pas";

/// Ce que dit une piece en image dont les mots lus ne se relisent pas.
const MOTS_ILLISIBLES: &str = "pièce scannée dont les mots lus ne se relisent pas : « Lire les pièces scannées », sous le compte rendu, la relit";

/// UNE PAGE LUE SUR SON IMAGE (`dit`, `importation::lecture`), reprise seulement si elle se recoupe (regle 1 : rien ne se
/// devine). Ce que la page des droits montre « à vérifier », l'import ne l'ecrit pas : la page se refuse, avec sa raison,
/// quand c'est une AEM (elle se reprend par son fichier ou son PDF), qu'elle ne se lit pas comme un bulletin, que la
/// personne ou l'employeur ne se verifient pas, que sa periode ou son brut ne sont pas surs, ou qu'elle se contredit (sur
/// un texte, le bulletin fait foi ; sur une image, c'est une lettre mal reconnue). Son numero d'objet ne se prend pas :
/// rien sur la page ne le verifie (comme la page des droits).
fn page_sur_image(dit: CeQueDitLaPage) -> Result<BulletinLu, (Sort, String)> {
    let refus = |sort: Sort, raison: &str| Err((sort, format!("lue sur l'image : {}", raison)));
    let (mut b, v) = match dit {
        CeQueDitLaPage::Aem(..) => return refus(Sort::NonReconnu, &socle::mots!("une AEM scannée ne se reprend pas ; déposez son fichier ou son PDF")),
        CeQueDitLaPage::SansPlace => return refus(Sort::NonReconnu, &socle::mots!("son texte ne se place pas sur son image")),
        CeQueDitLaPage::Refusee(r) => return refus(r.code(), &r.raison()),
        CeQueDitLaPage::Bulletin(_, Err(raison)) => return refus(Sort::Incomplet, &raison),
        CeQueDitLaPage::Bulletin(b, Ok((_, v))) => (*b, v),
    };
    if v.periode.sure().is_none() {
        return refus(Sort::Incomplet, &socle::mots!("la période ne se recoupe pas"));
    }
    if v.brut.sure().is_none() {
        return refus(Sort::Incomplet, &socle::mots!("le brut ne se recoupe pas"));
    }
    if let Some(a) = b.avertissements.iter().find(|a| matches!(a, bulletin_lu::Avertissement::Incoherence(_))) {
        return refus(Sort::Incoherent, &a.texte());
    }
    // LES LIGNES : seulement quand chacune se recoupe (sa quantite fois son taux, leur somme le brut) : cachets et
    // heures sont alors surs (`ce_qu_une_image_dit`).
    if let Some(r) = [v.cachets.absente(), v.heures.absente()].into_iter().flatten().next() {
        return refus(Sort::Incomplet, r);
    }
    if v.cachets.sure().is_none() || v.heures.sure().is_none() {
        return refus(Sort::Incomplet, &socle::mots!("ses lignes ne se recoupent pas"));
    }
    // LES NETS ET LES COTISATIONS : seulement quand la chaine entiere se recoupe (le brut moins les cotisations
    // salariales fait le net avant impot, moins l'impot le net a payer : `bulletin_lu::controler`) ; sinon aucun.
    let chaine = b.net_avant_impot.is_some() && b.total_salarie.is_some() && b.net_a_payer.is_some() && b.pas.as_ref().is_some_and(|p| p.montant.is_some());
    if !chaine {
        b.cotisations.clear();
        (b.total_salarie, b.net_avant_impot, b.net_a_payer, b.pas) = (None, None, None, None);
    }
    // CE QUE RIEN NE RECOUPE sur une image ne se reprend pas (regle 1) : une lettre mal reconnue y serait une valeur
    // fausse. Le NIR et le Siret se lisent avec leur cle (`lecture::bulletin_sur_image`).
    (b.numero, b.numero_objet, b.spectacle, b.analytique, b.contrat) = (None, None, None, None, None);
    (b.duree_du_travail, b.abattement) = (None, None);
    (b.total_employeur, b.net_social, b.net_imposable, b.cout_employeur) = (None, None, None, None);
    (b.regle_le, b.mode_reglement) = (None, None);
    b.cumuls.clear();
    let e = &mut b.entreprise;
    e.adresse.clear();
    (e.naf, e.urssaf, e.convention, e.licence) = (None, None, None, None);
    let s = &mut b.salarie;
    s.adresse.clear();
    (s.code, s.emploi, s.statut, s.conges_spectacles) = (None, None, None, None);
    Ok(b)
}

/// LA PAGE `page` DU FICHIER `i`, LUE COMME UN BULLETIN (`b`), prise pour la suite : comptee a son logiciel et a la
/// periode lue du fichier (`compte`), et gardee (`lus`) quand son NIR se lit ; sinon, son refus va au compte rendu du
/// fichier (`cr`).
fn prendre_la_page(i: usize, page: usize, b: BulletinLu, saisis: &HashSet<Mois>, cr: &mut Vec<PageCr>, lus: &mut Vec<Lu>, compte: &mut PagesDUnFichier) {
    let logiciel = match &b.logiciel {
        Some(l) => l.as_str().to_string(),
        None => "autre".to_string(),
    };
    *compte.par_logiciel.entry(logiciel).or_default() += 1;
    compte.lue = Some(match compte.lue {
        Some(p) => p.avec(&b.periode),
        None => b.periode,
    });
    let mois = b.periode.fin().mois_civil();
    let infos = InfosPage {
        logiciel: b.logiciel.clone(),
        numero: b.numero.clone(),
        periode: Some(b.periode),
        mois: Some(mois),
        ..InfosPage::default()
    };
    let refus = |sort: Sort, raison: String, infos: InfosPage| PageCr { page, sort, raison, infos, pour_l_editeur: None };
    let mois_saisi = saisis.contains(&mois);
    // LE BULLETIN FAIT FOI : une page qui se contredit (un centime sur le net) est reprise telle qu'imprimee.
    let incoherences: Vec<String> = b.avertissements.iter().filter(|a| matches!(a, bulletin_lu::Avertissement::Incoherence(_))).map(bulletin_lu::Avertissement::texte).collect();
    let (nir, cle_nir) = match nir_lu(&b) {
        Ok(Some(n)) => n,
        Ok(None) => {
            cr.push(refus(Sort::Incomplet, "le NIR ne se lit pas : la paie ne se rattache à aucune fiche".into(), infos));
            return;
        }
        Err(m) => {
            cr.push(refus(Sort::Incoherent, m.phrase, infos));
            return;
        }
    };
    // Les compteurs se font plus bas, quand tous les bulletins du salarie sont lus (`compter`).
    lus.push(Lu { fichier: i, page, b, nir, cle_nir, mois, mois_saisi, compteurs: Ok(Compteurs::default()), incoherences });
}

/// L'APERCU DES PIECES LUES `p` (`lire_les_pieces`) : de quelle entreprise chacune est, puis ce que l'import en ferait.
/// Les DSN et AEM de la compagnie se rangent sous `travail`, la ou `apercu_lu` les lit.
fn apercu_des_pieces(ctx: &Contexte, travail: &Path, p: PiecesLues, choisie: Option<&crate::import::EntrepriseChoisie>) -> R<DossierLu> {
    // 3. La compagnie : son Siren (`import::dsn_aem::siren_de_reference`, le meme pour l'export) -- la fiche, sinon les
    // DSN si elles n'en portent qu'un, sinon les bulletins et les AEM s'ils n'en portent qu'un, sinon l'entreprise des
    // pieces que la compagnie a choisie (`choisie`). Une DSN, une AEM ou un bulletin d'une autre entreprise n'est pas
    // repris ; d'une DSN ou d'une AEM ecartee, RIEN n'est lu. Quand rien ne dit laquelle des entreprises des pieces est
    // la compagnie, leurs pieces attendent qu'elle le dise (`entreprise_a_dire`) : `importer` le lui demande.
    let (reference, entreprises) = entreprises_des_pieces(&ctx.entreprise, &p);
    let a_dire = match reference {
        Some(_) => BTreeMap::new(),
        None => entreprises,
    };
    let siren = reference.clone().or_else(|| choisie.map(|c| c.siren().clone()));
    let PiecesLues { tri, pieces, mut pages, illisibles, sans_mots, contrats, lus, certificats, comptes: pages_des_fichiers } = p;
    let siren_fiche = ctx.entreprise.siren.portee().map(|s| s.trim().to_string());
    let mut gardes_cert: Vec<Attestee> = Vec::new();
    for c in certificats {
        let ecart = match (&c.c.employeur.siret, &siren) {
            (Some(s), Some(r)) if s.siren() != *r => {
                Some((Sort::AutreEntreprise, format!("{} d'une autre entreprise : son Siren n'est pas celui de la compagnie, non repris", c.nom())))
            }
            (Some(_), None) => Some((Sort::EntrepriseADire, import::dsn_aem::PLUSIEURS_ENTREPRISES.to_string())),
            _ => None,
        };
        match ecart {
            Some((sort, raison)) => pages.entry(c.fichier).or_default().push(PageCr { page: c.c.page, sort, raison, infos: InfosPage::default(), pour_l_editeur: None }),
            None => gardes_cert.push(c),
        }
    }
    let mut certificats = gardes_cert;
    let par_fin = |p: Option<Periode>| p.map(|p| (p.fin(), p.debut()));
    certificats.sort_by(|a, b| (par_fin(a.c.periode), a.fichier, a.c.page).cmp(&(par_fin(b.c.periode), b.fichier, b.c.page)));
    let mut gardes: Vec<Lu> = Vec::new();
    for l in lus {
        let ecart = match (siret_lu(&l.b), &siren) {
            (Some(s), Some(r)) if s.siren() != *r => {
                Some((Sort::AutreEntreprise, "bulletin d'une autre entreprise : son Siren n'est pas celui de la compagnie, non repris".to_string()))
            }
            (Some(_), None) => Some((Sort::EntrepriseADire, import::dsn_aem::PLUSIEURS_ENTREPRISES.to_string())),
            _ => None,
        };
        match ecart {
            Some((sort, raison)) => {
                let infos = infos_de(&l, None);
                pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort, raison, infos, pour_l_editeur: None });
            }
            None => gardes.push(l),
        }
    }
    let mut lus = gardes;
    lus.sort_by(|a, b| (a.b.periode.fin(), a.b.periode.debut(), a.fichier, a.page).cmp(&(b.b.periode.fin(), b.b.periode.debut(), b.fichier, b.page)));
    compter(&mut lus, ctx.lu.catalogues());

    // Les DSN et AEM de la compagnie, copiees la ou `apercu_lu` les lit, sous le nom de leur copie (`nom_copie`).
    // Un nom deja pris recoit un rang devant.
    let export = travail.join("export");
    let mut noms: BTreeMap<usize, String> = BTreeMap::new();
    let (mut dsn_dir, mut aem_dir): (Option<PathBuf>, Option<PathBuf>) = (None, None);
    let mut pris: HashSet<String> = HashSet::new();
    let mut ecartes: BTreeMap<usize, (Sort, String)> = BTreeMap::new();
    let mut avertis: BTreeMap<usize, String> = BTreeMap::new();
    for (i, aem, e) in &pieces {
        let f = &tri.fichiers[*i];
        match import::dsn_aem::verdict_entreprise(*aem, e, siren.as_ref()) {
            import::dsn_aem::Verdict::Ecartee(sort, raison) => {
                ecartes.insert(*i, (sort, raison.to_string()));
                continue;
            }
            import::dsn_aem::Verdict::Avertie(a) => {
                avertis.insert(*i, a.to_string());
            }
            import::dsn_aem::Verdict::Reprise => {}
        }
        let sous = if *aem { "AEM_EDI" } else { "DSN" };
        let d = export.join(sous);
        std::fs::create_dir_all(&d).map_err(|e| socle::echec::du_disque(&d, &e).reclasser(Classe::Disque))?;
        // Le nom de sa copie ; une piece sans empreinte (une entree d'archive qui ne s'est pas extraite) n'en a pas, elle
        // se copie sous le nom de sa sorte.
        let base = match nom_copie(f)? {
            Some(n) => n.to_string(),
            None => if *aem { "fichier.txt".to_string() } else { "fichier.dsn".to_string() },
        };
        let mut nom = base.clone();
        let mut k = 2;
        while !pris.insert(format!("{}/{}", sous, nom)) {
            nom = format!("{}-{}", k, base);
            k += 1;
        }
        std::fs::copy(&f.disque, d.join(&nom)).map_err(|e| erreur(Classe::Disque, socle::mots!("{} : {}", f.chemin, e)))?;
        noms.insert(*i, nom);
        if *aem {
            aem_dir = Some(d);
        } else {
            dsn_dir = Some(d);
        }
    }

    // 4. Les DSN et AEM par l'import existant ; les NIR des bulletins y comptent comme des fiches a venir.
    let a_venir: HashSet<Nir> = lus.iter().map(|l| l.nir.clone()).chain(certificats.iter().filter_map(|c| c.c.identite.nir.clone())).collect();
    let mut ap = ri::apercu_lu(ctx, dsn_dir.as_deref(), aem_dir.as_deref(), ctx.aujourdhui, &a_venir)?;

    let mut par_nir: HashMap<Nir, IdSalarie> = HashMap::new();
    for (cle, s) in &ctx.salaries {
        if let Some(n) = s.nir.dite() {
            par_nir.insert(n.clone(), cle.clone());
        }
    }
    // La cle de la fiche du NIR ; `None` : sa fiche est a creer.
    let cle_de = |nir: &Nir| par_nir.get(nir).cloned();
    // LES CONTRATS ATTESTES : l'historique, puis ce que chaque piece de cet import retient (`import::attestes`).
    let nir_de_cle: HashMap<IdSalarie, Nir> = par_nir.iter().map(|(n, c)| (c.clone(), n.clone())).collect();
    let mut registre = Registre::de_l_historique(ctx, &nir_de_cle)?;
    let historique_paies: Vec<PaieLue> = ri::paies_historique(ctx)?.into_iter().map(engagement::importe::PaieRelue::a_l_apercu).collect();
    let hist_par_cle: HashMap<(Mois, Option<IdSalarie>, CleDePaieVersee), PaieLue> = historique_paies.iter().map(|x| (x.cle(), x.clone())).collect();

    // CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS (`engagement::etats::IdentiteDePaie::payee_par`, la regle que la lecture
    // applique aussi) : ici, ce que chaque engagement valide a paye le mois, lu comme la lecture le lit
    // (`IdentiteDePaie::d_un_engagement`) ; un engagement en saisie n'a rien paye, un engagement dont le contrat du mois ne
    // se lit pas ne compte pas (son propre calcul le refuse la ou il se regarde). Une paie de DSN, un bulletin du meme
    // salarie dont la periode chevauche ce qu'une paie d'ici a paye (le numero, quand la piece ne dit pas ses dates) ne se
    // reprennent pas ; le compte rendu le dit une fois par mois et par salarie, ou une fois pour une DSN dont aucune paie
    // n'est reprise (la DSN que ce logiciel a faite). Ce que la piece dit d'autre (la configuration, une fiche) se prend.
    let mois_a_voir: std::collections::BTreeSet<Mois> =
        ap.paies.iter().filter(|x| x.salarie.is_some()).map(|x| x.mois).chain(lus.iter().filter(|l| l.mois_saisi).map(|l| l.mois)).collect();
    let mut ici: HashMap<Mois, Vec<IdentiteDePaie>> = HashMap::new();
    if !mois_a_voir.is_empty() {
        let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).map_err(|m| m.reclasser(Classe::Refuse))?;
        for o in &stock.objets().map_err(|m| m.reclasser(Classe::Refuse))? {
            for m in &mois_a_voir {
                if let Some(i) = IdentiteDePaie::d_un_engagement(o, *m, &ctx.lu.catalogues)? {
                    ici.entry(*m).or_default().push(i);
                }
            }
        }
    }
    let paye_ici = |mois: Mois, piece: Option<&IdentiteDePaie>| -> bool {
        piece.is_some_and(|p| ici.get(&mois).is_some_and(|v| v.iter().any(|i| p.payee_par(i))))
    };
    // Une paie declaree (une DSN de cet apercu, une paie de l'historique), telle que sa piece la dit.
    let identite = |x: &PaieLue| -> Option<IdentiteDePaie> { Some(IdentiteDePaie::d_une_piece(x.salarie.clone()?, x.paie.numero_dit(), x.paie.periode)) };
    // Les DSN qui portent une paie deja payee ici, et chaque (mois, salarie) a dire, avec la DSN qui le porte.
    let mut non_reprises: HashSet<String> = HashSet::new();
    let mut payees_ici: Vec<(Mois, IdSalarie, Option<String>)> = Vec::new();
    let mut ecartees: HashSet<(Mois, Option<Nir>, NumeroContrat)> = HashSet::new();
    ap.paies.retain(|x| {
        let Some(piece) = identite(x).filter(|p| paye_ici(x.mois, Some(p))) else { return true };
        let fichier = x.paie.fichier.as_ref().map(|f| f.texte().to_string());
        if let Some(f) = &fichier {
            non_reprises.insert(f.clone());
        }
        if let Some(n) = x.paie.contrat.numero_declare() {
            ecartees.insert((x.mois, x.paie.nir.clone(), n.clone()));
        }
        payees_ici.push((x.mois, piece.salarie, fichier));
        false
    });
    ap.sans_nets.retain(|s| !ecartees.contains(&(s.mois, s.nir.clone(), s.contrat.clone())));
    // Rien a faire (`import::Apercu::rien_a_faire`), sans les paies qui ne se reprennent pas.
    ap.reponse.rien_a_faire = ap.rien_a_faire(&hist_par_cle.keys().cloned().collect());
    // LA PAIE DECLAREE QU'UN BULLETIN COMPLETE (une DSN de cet apercu, une paie deja reprise que ce logiciel ne paie pas) :
    // un bulletin dont la periode la chevauche la complete, meme d'un mois saisi ici ; les autres paies du salarie ce
    // mois-la n'y changent rien.
    let a_completer: Vec<(Mois, IdentiteDePaie)> = ap
        .paies
        .iter()
        .chain(historique_paies.iter().filter(|x| !paye_ici(x.mois, identite(x).as_ref())))
        .filter_map(|x| Some((x.mois, identite(x)?)))
        .collect();
    let mut gardes: Vec<Lu> = Vec::new();
    for l in lus {
        let numero = l.b.contrat.as_deref().and_then(NumeroContrat::d_une_piece);
        let piece = cle_de(&l.nir).map(|c| IdentiteDePaie::d_une_piece(c, numero, Some(l.b.periode.into())));
        let complete = |p: &IdentiteDePaie| a_completer.iter().any(|(m, d)| *m == l.mois && p.payee_par(d));
        match piece {
            Some(p) if l.mois_saisi && paye_ici(l.mois, Some(&p)) && !complete(&p) => {
                payees_ici.push((l.mois, p.salarie, None));
                let raison = "déjà payé dans ce logiciel".to_string();
                pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort: Sort::DejaSaisi, raison, infos: infos_de(&l, None), pour_l_editeur: None });
            }
            _ => gardes.push(l),
        }
    }
    let lus = gardes;
    let mut nirs_dsn: HashSet<Nir> = HashSet::new();
    for a in &ap.a_creer {
        nirs_dsn.extend(a.nir().cloned());
    }

    // LA CONVENTION COLLECTIVE DE L'IMPORT : celle de la fiche Employeur, sinon celle que les DSN declarent
    // (S21.G00.11.022, S21.G00.40.017), sinon celle que les bulletins impriment, sinon celle des AEM (`EMP_IDCC`, « N°
    // IDCC »). C'est sous elle que se resout le metier d'un salarie qu'une fiche cree (`statut_et_metier`) ; un bulletin
    // qui imprime la sienne se resout sous la sienne. Aucune : la fiche la demandera (`idcc`), rien ne se suppose : le
    // champ d'une convention tient a des faits que les pieces ne portent pas (financement, label, gouvernance : CCN 3090
    // art. 1er, CCNEAC art. I.1, `atelier/reference/sources/conventions-champ-d-application/`).
    let idcc_lus: Vec<Option<droit::fiche::Idcc>> = lus.iter().map(|l| idcc_du_bulletin(&l.b)).collect::<R<_>>()?;
    let convention: Option<droit::fiche::Idcc> = ctx
        .entreprise
        .idcc
        .clone()
        .or_else(|| ap.convention.clone())
        .or_else(|| idcc_lus.iter().rev().flatten().next().cloned())
        .or_else(|| certificats.iter().rev().find_map(|c| c.aem.as_ref().and_then(|a| a.idcc.clone())));
    // La convention sous laquelle se resolvent les pieces d'un salarie : celle que son bulletin le plus recent imprime,
    // sinon celle de l'import.
    let convention_des = |rangs: &[usize]| rangs.iter().rev().find_map(|&k| idcc_lus[k].clone()).or_else(|| convention.clone());

    // Le sort des DSN et des AEM, avant que les bulletins ne completent les paies.
    let mut sorts_export: BTreeMap<usize, (Sort, String)> = BTreeMap::new();
    // Les personnes mises de cote (`importation::identite`) : rien d'elles ne se reprend avant la reponse.
    let en_question: HashSet<Nir> = ap.reponse.identites.iter().map(|q| q.nir.clone()).collect();
    // Les DSN dont aucune paie n'est reprise, toutes deja payees ici : leur sort le dit, une fois pour la piece.
    let mut faites_ici: HashSet<String> = HashSet::new();
    for (i, nom) in &noms {
        let f = &tri.fichiers[*i];
        if f.sorte == Sorte::Dsn {
            let mut n = 0usize;
            let mut nouveaux = 0usize;
            for x in ap.paies.iter().filter(|x| x.paie.fichier.as_ref().map(NomDeFichier::texte) == Some(nom.as_str())) {
                n += 1;
                if !hist_par_cle.contains_key(&x.cle()) {
                    nouveaux += 1;
                }
            }
            // Une DSN triee porte toujours son mois (`tri`) ; elle se nomme par lui.
            let dsn: String = match &f.mois {
                Some(m) => format!("DSN de {}", m),
                None => "DSN".to_string(),
            };
            // Les versements d'une personne mise de cote attendent la reponse a sa question d'identite.
            let attente = match ap.paies_en_question.get(nom.as_str()).copied() {
                Some(k) if k > 0 => format!(" ; {} d'une personne qui ressemble à une fiche sans numéro de sécurité sociale, repris après votre réponse", socle::ecran::compte(k, "versement", "versements")),
                _ => String::new(),
            };
            if n == 0 && non_reprises.contains(nom.as_str()) && attente.is_empty() {
                faites_ici.insert(nom.to_string());
                let dsn: String = match &f.mois {
                    Some(m) => format!("DSN {}", socle::texte::de(&m.libelle(Graphie::Accentuee))),
                    None => "DSN".to_string(),
                };
                sorts_export.insert(*i, (Sort::DejaSaisi, format!("{} : ces paies sont déjà faites dans ce logiciel.", dsn)));
                continue;
            }
            sorts_export.insert(*i, match (n, nouveaux) {
                (0, _) if !attente.is_empty() => (Sort::Repris, format!("{} : aucun versement à reprendre maintenant{}", dsn, attente)),
                (0, _) => (Sort::Repris, format!("{} : aucun versement à reprendre (DSN sans versement, ou remplacée par une DSN du même mois déposée après)", dsn)),
                (n, 0) if attente.is_empty() => (Sort::DejaRepris, format!("{} : {}", dsn, socle::ecran::compte(n, "versement, déjà dans l'historique", "versements, déjà dans l'historique"))),
                (n, k) => (Sort::Repris, format!("{} : {}, dont {} à reprendre{}", dsn, socle::ecran::compte(n, "versement", "versements"), k, attente)),
            });
        } else {
            let (mut n, mut nouveaux, mut sans, mut attendent) = (0usize, 0usize, 0usize, 0usize);
            for c in ap.contrats.iter().filter(|c| c.fichier.texte() == nom) {
                n += 1;
                // Le contrat d'une personne mise de cote attend la reponse a sa question d'identite : il n'est pas
                // « sans fiche ».
                if en_question.contains(&c.nir) {
                    attendent += 1;
                    continue;
                }
                if !par_nir.contains_key(&c.nir) && !nirs_dsn.contains(&c.nir) && !a_venir.contains(&c.nir) {
                    sans += 1;
                    continue;
                }
                let ligne = import::dsn_aem::ligne_du_contrat(c, cle_de(&c.nir));
                if registre.pareils(&c.nir, &c.periode, ligne.contrat.numero_objet.as_ref(), ligne.contrat.nature, Source::Aem).is_empty() {
                    registre.ajouter(&c.nir, ligne, c.periode, Source::Aem, BlocDImport::Declarations)?;
                    nouveaux += 1;
                }
            }
            let mut sans_txt = if sans > 0 { format!(" ; {} sans fiche (NIR qu'aucune DSN ni aucun bulletin ne déclare)", sans) } else { String::new() };
            if attendent > 0 {
                sans_txt.push_str(&format!(" ; {} d'une personne qui ressemble à une fiche sans numéro de sécurité sociale, repris après votre réponse", attendent));
            }
            // `importation::lire_aem` garde un contrat une fois : un fichier qui ne rend rien a ete lu ailleurs, sauf
            // s'il est dans ses illisibles.
            let illisible =
                ap.reponse.avertissements.iter().any(|x| x.strip_prefix("AEM illisible, ignorée : ").is_some_and(|r| r.split(" : ").next() == Some(nom.as_str())));
            sorts_export.insert(*i, match (n, nouveaux) {
                (0, _) if illisible => (Sort::NonReconnu, "AEM dont les enregistrements ne se lisent pas".to_string()),
                (0, _) => (Sort::DejaRepris, "AEM : ses contrats attestés sont déjà dans un autre fichier du dossier".to_string()),
                (n, 0) if sans == 0 && attendent == 0 => (Sort::DejaRepris, format!("AEM : {}", socle::ecran::compte(n, "contrat attesté, déjà dans l'historique", "contrats attestés, déjà dans l'historique"))),
                (n, k) => (Sort::Repris, format!("AEM : {}, dont {}{}", socle::ecran::compte(n, "contrat attesté", "contrats attestés"), socle::ecran::compte(k, "nouveau", "nouveaux"), sans_txt)),
            });
        }
    }
    // Les DSN et AEM ecartees (une autre entreprise, ou rien ne dit laquelle) : rien n'en a ete lu. Une AEM dont le Siret
    // ne se lit pas passe, et le dit.
    sorts_export.extend(ecartes);
    let mut avertissements_aem: Vec<String> = Vec::new();
    for (i, a) in &avertis {
        if let Some((_, raison)) = sorts_export.get_mut(i) {
            *raison = format!("{} ; {}", raison, a);
        }
        // Une AEM qui passe avec un avertissement est copiee : elle a son nom de copie.
        let nom: String = noms.get(i).iter().map(|n| format!(" : {}", n)).collect();
        avertissements_aem.push(format!("AEM reprise, mais {}{}", a, nom));
    }
    ap.reponse.avertissements.extend(avertissements_aem);
    // Ce qui est deja paye ici, une fois par mois et par salarie, hors des DSN que leur sort dit entieres.
    let mut dits: HashSet<(Mois, IdSalarie)> = HashSet::new();
    for (mois, cle, fichier) in payees_ici {
        if fichier.is_some_and(|f| faites_ici.contains(&f)) || !dits.insert((mois, cle.clone())) {
            continue;
        }
        let phrase = engagement::etats::phrase_deja_payee_ici(mois, Some(&ctx.nomme(&cle)), Graphie::TitreAccentue);
        ap.reponse.avertissements.push(format!("{} : cette paie n'est pas reprise une seconde fois.", phrase));
    }

    let mut reponse = ap.reponse;
    let mut nouvelles_fiches = 0usize;
    let chemin_de = |l: &Lu| tri.fichiers[l.fichier].chemin.clone();

    // 5. Les salaries, par NIR : champ par champ, le bulletin le plus recent qui l'imprime. Ceux que les DSN et les AEM
    // deposees creent sont deja dans la reponse : les pieces d'ici ne les comptent pas (`nouvelles_fiches`).
    let crees_avant = reponse.salaries.len();
    let mut par_salarie: BTreeMap<Nir, Vec<usize>> = BTreeMap::new();
    for (k, l) in lus.iter().enumerate() {
        par_salarie.entry(l.nir.clone()).or_default().push(k);
    }
    for (nir, rangs) in &par_salarie {
        let siens: Vec<&Lu> = rangs.iter().map(|&k| &lus[k]).collect();
        let (proposees, fautes) = fiche_salarie(nir, &siens, convention_des(rangs).as_ref())?;
        if let Some(cle) = par_nir.get(nir) {
            let fiche = &ctx.salaries[cle];
            let ec = ecarts_salarie(&fiche.champs, &siens, &chemin_de);
            // Ce qui y est vide, de ce que les bulletins impriment (la fiche qu'ils creeraient) ; ce que la DSN complete
            // deja garde la valeur de la DSN (`completer::ajouter`).
            let champs = completer::champs_a_completer::<FicheSalarieDatee>(&fiche.champs, &proposees)?;
            let entree = fiche_existante(&mut reponse.salaries, &FicheNommee::Salarie(cle.clone()), || libelle_salarie(fiche));
            entree.ajouter_ecarts(ec);
            noter_par_champ(entree, &champs, &siens, &chemin_de)?;
            entree.ajouter_anomalies(redemandees(&fiche.champs, &fautes)?);
            completer::ajouter(&mut ap.a_completer, FicheNommee::Salarie(cle.clone()), &FicheProposee::Salarie(champs))?;
            continue;
        }
        if nirs_dsn.contains(nir) {
            // LA DSN LA CREE, LE BULLETIN LA COMPLETE : ce que la DSN ne porte pas (le n° Congés Spectacles,
            // une adresse qu'elle n'a pas) vient du bulletin ; ce que la DSN donne reste.
            completer_a_creer::<FicheSalarieDatee>(&mut ap.a_creer, &mut reponse, Some(nir), &proposees, fautes)?;
            noter_le_matricule(&ap.a_creer, &mut ap.matricules_lus_dans, nir, Source::Bulletin);
            continue;
        }
        let libelle = libelle_propose(&proposees);
        let proposees = FicheProposee::Salarie(proposees);
        let anomalies = verifier_comme_a_l_ecriture(&proposees, &fautes)?;
        reponse.salaries.push(FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Salarie), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &proposees));
        ap.a_creer.push(ACreer { rang: Some(reponse.salaries.len() - 1), donnees: proposees, fautes });
        noter_le_matricule(&ap.a_creer, &mut ap.matricules_lus_dans, nir, Source::Bulletin);
        nouvelles_fiches += 1;
    }

    // 5b. Les salaries des certificats Congés Spectacles et des AEM en PDF : ils completent la fiche qui existe ou que les
    // DSN et les bulletins creent (ce qui y est vide), et creent celle d'un intermittent qu'aucune autre piece ne porte.
    let chemin_cert = |c: &Attestee| tri.fichiers[c.fichier].chemin.clone();
    let origine_cert = |c: &Attestee| Origine::piece(c.piece(), chemin_cert(c), c.c.page, c.mois());
    let mut par_salarie_cert: BTreeMap<Nir, Vec<usize>> = BTreeMap::new();
    for (k, c) in certificats.iter().enumerate() {
        if let Some(n) = &c.c.identite.nir {
            par_salarie_cert.entry(n.clone()).or_default().push(k);
        }
    }
    // Les fiches que les pieces creent, et parmi elles celles des salaries, par sorte de piece (`Attestee::piece`).
    let mut fiches_certificats: BTreeMap<Source, usize> = BTreeMap::new();
    let mut salaries_certificats: BTreeMap<Source, usize> = BTreeMap::new();
    for (nir, rangs) in &par_salarie_cert {
        let siens: Vec<&Attestee> = rangs.iter().map(|&k| &certificats[k]).collect();
        let dernier = siens[siens.len() - 1];
        // La convention de ses pieces : celle de son AEM la plus recente qui l'imprime, sinon celle de l'import.
        let convention_cert = siens.iter().rev().find_map(|c| c.aem.as_ref().and_then(|a| a.idcc.clone())).or_else(|| convention.clone());
        let (proposees, fautes) = fiche_de_certificats(nir, &siens, convention_cert.as_ref())?;
        if let Some(cle) = par_nir.get(nir) {
            let fiche = &ctx.salaries[cle];
            let champs = FicheProposee::Salarie(completer::champs_a_completer::<FicheSalarieDatee>(&fiche.champs, &proposees)?);
            let entree = fiche_existante(&mut reponse.salaries, &FicheNommee::Salarie(cle.clone()), || libelle_salarie(fiche));
            entree.noter(&champs.valeurs_dites(), &origine_cert(dernier));
            entree.ajouter_anomalies(redemandees(&fiche.champs, &fautes)?);
            completer::ajouter(&mut ap.a_completer, FicheNommee::Salarie(cle.clone()), &champs)?;
            continue;
        }
        if rang_a_creer(&ap.a_creer, NomDeFiche::Salarie, Some(nir)).is_some() {
            completer_a_creer::<FicheSalarieDatee>(&mut ap.a_creer, &mut reponse, Some(nir), &proposees, fautes)?;
            noter_le_matricule(&ap.a_creer, &mut ap.matricules_lus_dans, nir, dernier.piece());
            continue;
        }
        let libelle = libelle_propose(&proposees);
        let proposees = FicheProposee::Salarie(proposees);
        let anomalies = verifier_comme_a_l_ecriture(&proposees, &fautes)?;
        let mut entree = FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Salarie), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &proposees);
        entree.lu_dans = Some(origine_cert(dernier));
        reponse.salaries.push(entree);
        ap.a_creer.push(ACreer { rang: Some(reponse.salaries.len() - 1), donnees: proposees, fautes });
        noter_le_matricule(&ap.a_creer, &mut ap.matricules_lus_dans, nir, dernier.piece());
        nouvelles_fiches += 1;
        *fiches_certificats.entry(dernier.piece()).or_default() += 1;
        *salaries_certificats.entry(dernier.piece()).or_default() += 1;
    }

    // 5c. Active ou archivee, chaque fiche de salarie a creer, de ce que toutes ses pieces disent de la derniere fois
    // qu'elles le portent (`import::derniere_piece`) : un bulletin, la periode de sa paie ; une AEM, son mois et la fin du
    // contrat quand elle la dit ; un certificat, le contrat qu'il atteste. Les DSN et les AEM
    // deposees y sont deja (`ri::apercu_lu`).
    for l in &lus {
        ap.derniere_piece.entry(Some(l.nir.clone())).or_default().porte(l.mois);
    }
    for c in &certificats {
        let Some(nir) = &c.c.identite.nir else { continue };
        let d = ap.derniere_piece.entry(Some(nir.clone())).or_default();
        if let Some(m) = c.mois() {
            d.porte(m);
        }
        match &c.aem {
            // Une AEM « en cours » dit que le contrat continue apres son mois, pas qu'il court aujourd'hui : elle ne date
            // que son mois, deja porte.
            Some(a) => {
                if let Some(f) = a.fin_contrat {
                    d.contrat(f);
                }
            }
            None => {
                if let Some(p) = c.c.periode {
                    d.contrat(p.fin());
                }
            }
        }
    }
    // Un salarie que ses pieces ne nomment pas reste de cote : sa fiche ne se compte plus parmi celles a creer, ni ses
    // bulletins parmi ceux repris (6, `sans_nom`).
    let sans_nom = ecarter_les_sans_nom(&mut ap.a_creer, &mut reponse);
    for e in reponse.salaries.iter().skip(crees_avant).filter(|e| e.etat == EtatFiche::DeCote) {
        nouvelles_fiches = nouvelles_fiches.saturating_sub(1);
        if let Some(source) = e.lu_dans.as_ref().map(|o| o.source) {
            for compte in [&mut fiches_certificats, &mut salaries_certificats] {
                if let Some(n) = compte.get_mut(&source) {
                    *n = n.saturating_sub(1);
                }
            }
        }
    }
    ranger_les_salaries(&mut ap.a_creer, &mut reponse, &ap.derniere_piece, ctx.aujourdhui)?;

    // 6. L'entreprise : creee des bulletins si ni la fiche ni une DSN ne la donne ; sinon ses ecarts.
    if ap.licences.is_empty() {
        ap.licences = licences_lues(&lus);
    }
    if let Some(dernier) = lus.iter().rev().find(|l| siret_lu(&l.b).is_some()).or(lus.last()) {
        let (proposees, fautes) = fiche_entreprise(&lus, dernier)?;
        if siren_fiche.is_some() {
            let fiche: &ChampsEntreprise = &ctx.entreprise;
            let ec = ecarts_entreprise(fiche, &proposees, dernier, &chemin_de(dernier));
            let entree = entreprise_existante(&mut reponse, ctx);
            entree.ajouter_ecarts(ec);
            let champs = FicheProposee::Entreprise(completer::champs_a_completer::<FicheEntrepriseDatee>(fiche, &proposees)?);
            entree.noter(&champs.valeurs_dites(), &Origine::bulletin(Some(chemin_de(dernier)), Some(dernier.page)));
            entree.ajouter_anomalies(redemandees(fiche, &fautes)?);
            completer::ajouter(&mut ap.a_completer, FicheNommee::Entreprise, &champs)?;
        } else if reponse.entreprise.as_ref().is_some_and(|e| e.etat == EtatFiche::ACreer) {
            // La fiche que les DSN creent, completee de ce que le bulletin imprime et qu'elles ne portent pas (3d).
            completer_a_creer::<FicheEntrepriseDatee>(&mut ap.a_creer, &mut reponse, None, &proposees, fautes)?;
        } else if reponse.entreprise.is_none() {
            creer_l_entreprise(ctx, &mut ap.a_creer, &mut reponse, proposees, fautes, None)?;
            nouvelles_fiches += 1;
        }
    }

    // 6b. L'entreprise des certificats et des AEM : son numero d'adherent a la Caisse (« COMPTE »), que ni le bulletin ni la DSN
    // n'imprime toujours, son Siret et sa raison sociale ; comme pour un bulletin, la fiche qui existe garde ce qu'elle a.
    if let Some(dernier) = certificats.iter().rev().find(|c| c.c.employeur.siret.is_some()).or(certificats.last()) {
        let (proposees, fautes) = entreprise_du_certificat(dernier)?;
        if siren_fiche.is_some() {
            let mut ec = Vec::new();
            if let Some(compte) = &dernier.c.compte {
                let a = ctx.entreprise.congesspectacles_adherent.portee().map(documents::conges_spectacles::forme_adherent);
                if let Some(a) = a.filter(|a| a != compte) {
                    let (fichier, page, lu) = (chemin_cert(dernier), dernier.c.page, compte.clone());
                    let par = if dernier.aem.is_some() { DitPar::Aem { aem: lu, fichier, page } } else { DitPar::Certificat { certificat: lu, fichier, page } };
                    ec.push(Ecart::new(documents::conges_spectacles::CLE_ADHERENT, ValeurDeCase::texte(a), par));
                }
            }
            let fiche: &ChampsEntreprise = &ctx.entreprise;
            let entree = entreprise_existante(&mut reponse, ctx);
            entree.ajouter_ecarts(ec);
            let champs = FicheProposee::Entreprise(completer::champs_a_completer::<FicheEntrepriseDatee>(fiche, &proposees)?);
            entree.noter(&champs.valeurs_dites(), &origine_cert(dernier));
            entree.ajouter_anomalies(redemandees(fiche, &fautes)?);
            completer::ajouter(&mut ap.a_completer, FicheNommee::Entreprise, &champs)?;
        } else if ap.a_creer.iter().any(|a| a.donnees.nom() == NomDeFiche::Entreprise) {
            completer_a_creer::<FicheEntrepriseDatee>(&mut ap.a_creer, &mut reponse, None, &proposees, fautes)?;
        } else if reponse.entreprise.is_none() {
            creer_l_entreprise(ctx, &mut ap.a_creer, &mut reponse, proposees, fautes, Some(origine_cert(dernier)))?;
            nouvelles_fiches += 1;
            *fiches_certificats.entry(dernier.piece()).or_default() += 1;
        }
    }

    // 7. Les spectacles, par numero d'objet, avec leur titre quand le bulletin le donne.
    let mut connus: HashMap<NumeroObjetSpectacle, droit::contexte::IdSpectacle> = HashMap::new();
    for (cle, sp) in &ctx.spectacles {
        if let Some(numero) = sp.numero_objet.dite() {
            connus.insert(numero.en_capitales(), cle.clone());
        }
    }
    let mut par_objet: BTreeMap<NumeroObjetSpectacle, Vec<usize>> = BTreeMap::new();
    for (k, l) in lus.iter().enumerate() {
        if let Some(o) = objet_imprime(&l.b) {
            par_objet.entry(o.en_capitales()).or_default().push(k);
        }
    }
    let mut objets: Vec<(NumeroObjetSpectacle, Vec<usize>)> = par_objet.into_iter().collect();
    objets.sort_by(|a, b| (lus[a.1[0]].b.periode.fin(), &a.0).cmp(&(lus[b.1[0]].b.periode.fin(), &b.0)));
    for (numero, rangs) in &objets {
        let titre = rangs.iter().rev().find_map(|&k| lus[k].b.spectacle.clone().filter(|t| !t.trim().is_empty()));
        let porteur = rangs.iter().rev().find(|&&k| lus[k].b.spectacle.as_ref().is_some_and(|t| !t.trim().is_empty())).map(|&k| &lus[k]);
        let analytique = rangs.iter().rev().find_map(|&k| lus[k].b.analytique.clone().filter(|t| !t.trim().is_empty()));
        // LE TITRE QUE L'IMPORT PROPOSE : celui de la ligne « Spectacle » du bulletin ; a defaut, la case « Analytique »,
        // ou un logiciel (sPAIEctacle) imprime le titre du spectacle. Il se propose, il ne s'ecrit pas : la fiche garde
        // « A COMPLETER » et « Pour démarrer » demande de le valider ou de le corriger (`declarations::demarrage`). La case
        // « Analytique » qui porte le titre n'est pas un code analytique.
        let propose: Option<(String, &'static str)> = match (&titre, &analytique) {
            (Some(t), _) => Some((t.clone(), "Spectacle")),
            (None, Some(a)) => Some((a.clone(), "Analytique")),
            (None, None) => None,
        };
        let analytique = analytique.filter(|_| titre.is_some());
        // Le titre propose, en notes de la fiche (`titre_propose`, `titre_lu_dans`), que « Pour démarrer » lit.
        let proposition = |s: &mut ChampsSpectacle| {
            if let Some((t, lu_dans)) = &propose {
                s.titre_propose = Some(t.clone());
                s.titre_lu_dans = Some(lu_dans.to_string());
            }
        };
        // Ce que les bulletins proposent a la fiche : le code analytique qu'ils impriment, s'ils en impriment un.
        let (code, fautes_du_code) = code_propose(analytique.as_deref());
        if let Some(cle) = connus.get(numero) {
            let fiche: &ChampsSpectacle = &ctx.spectacles[cle];
            let titre_dit = fiche.valeur_ecrite(CaseSpectacle::Titre.into()).filter(|v| !crate::fiches::case_vide(Some(v)));
            let mut ec = Vec::new();
            // UN TITRE VIDE OU « A COMPLETER » (celui que l'import des DSN donne, la DSN ne portant pas le titre) recoit
            // le titre propose ; un vrai titre saisi reste, et l'ecart avec la ligne « Spectacle » est seulement signale.
            if let (Some(t), Some(p), Some(a)) = (&titre, porteur, &titre_dit) {
                if a.ecrite().mot().is_some_and(|m| compare(m) != compare(t)) {
                    ec.push(Ecart::new(CaseSpectacle::Titre, a.clone(), DitPar::Bulletin { bulletin: t.clone(), fichier: chemin_de(p), page: p.page }));
                }
            }
            let mut champs = completer::champs_a_completer::<FicheSpectacleDatee>(fiche, &code)?;
            // Le titre se propose a une fiche sans titre qui n'en a pas deja un a valider : comme toute case, la
            // proposition ne remplit qu'une case vide.
            if titre_dit.is_none() && fiche.titre_propose.as_deref().is_none_or(|t| t.trim().is_empty()) {
                proposition(&mut champs);
            }
            let origine = Origine::bulletin(porteur.map(chemin_de), porteur.map(|p| p.page));
            let titre_de_la_fiche = match fiche.titre.remplie() {
                Some(t) => t.to_string(),
                None => "Spectacle sans titre".to_string(),
            };
            let champs = FicheProposee::Spectacle(champs);
            let entree = fiche_existante(&mut reponse.spectacles, &FicheNommee::Spectacle(cle.clone()), || format!("{} ({})", titre_de_la_fiche, numero));
            entree.ajouter_ecarts(ec);
            entree.noter(&champs.valeurs_dites(), &origine);
            entree.ajouter_anomalies(redemandees(fiche, &fautes_du_code)?);
            completer::ajouter(&mut ap.a_completer, FicheNommee::Spectacle(cle.clone()), &champs)?;
            continue;
        }
        let deja_la = spectacle_du_numero(&reponse.spectacles, numero, true);
        if let Some(rang) = deja_la {
            // Un objet que les DSN ou les AEM creent : le bulletin lui propose son titre.
            let Some(a) = ap.a_creer.iter_mut().find(|a| a.donnees.nom() == NomDeFiche::Spectacle && a.rang == Some(rang)) else { continue };
            let nom = a.donnees.nom();
            let Some(s) = FicheSpectacleDatee::de_la_proposee(&mut a.donnees) else { return Err(import::proposee::deux_sortes(NomDeFiche::Spectacle, nom)) };
            proposition(s);
            s.completer_de(&code);
            a.fautes.extend(fautes_du_code);
            let anomalies = verifier_comme_a_l_ecriture(&a.donnees, &a.fautes)?;
            reponse.spectacles[rang].poser(&a.donnees, anomalies);
            continue;
        }
        // Un numero d'objet est lu sur un bulletin au moins : il a son premier et son dernier mois.
        let (Some(premier), Some(dernier)) = (rangs.iter().map(|&k| lus[k].mois).min(), rangs.iter().map(|&k| lus[k].mois).max()) else { continue };
        let sp = SpectacleDesPieces {
            titre: proposee::A_COMPLETER,
            numero_objet: numero.clone(),
            actif: import::derniere_piece::recente(dernier, ctx.aujourdhui)?,
            note: format!("bulletins de {} a {} ({} bulletin(s))", premier, dernier, rangs.len()),
            code_analytique: analytique.clone(),
            titre_propose: propose.as_ref().map(|p| p.0.clone()),
            titre_lu_dans: propose.as_ref().map(|p| p.1),
        };
        let (donnees, fautes) = proposee::de(&sp)?;
        let donnees = FicheProposee::Spectacle(donnees);
        let anomalies = verifier_comme_a_l_ecriture(&donnees, &fautes)?;
        let libelle = match &propose {
            Some((t, _)) => format!("numéro d'objet {}, titre proposé « {} » (bulletins de {} à {})", numero, t, premier, dernier),
            None => format!("numéro d'objet {}, sans titre (bulletins de {} à {})", numero, premier, dernier),
        };
        reponse.spectacles.push(FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Spectacle), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &donnees));
        ap.a_creer.push(ACreer { rang: Some(reponse.spectacles.len() - 1), donnees, fautes });
        nouvelles_fiches += 1;
    }
    // 7b. Les numeros d'objet des AEM en PDF qu'aucune fiche, aucune DSN ni aucun bulletin ne connait : un spectacle a
    // creer, sans titre (l'AEM ne l'imprime pas), comme ceux des AEM deposees.
    let mut objets_aem: BTreeMap<NumeroObjetSpectacle, Vec<Mois>> = BTreeMap::new();
    for a in certificats.iter().filter_map(|c| c.aem.as_ref()) {
        if let (Some(o), Some(m)) = (&a.numero_objet, a.mois) {
            objets_aem.entry(o.en_capitales()).or_default().push(m);
        }
    }
    for (numero, mois) in objets_aem {
        let deja_la = spectacle_du_numero(&reponse.spectacles, &numero, false).is_some();
        let a_creer = ap.a_creer.iter().filter_map(|a| a.donnees.spectacle()).any(|s| s.numero_objet.as_ref().is_some_and(|n| n.meme(&numero)));
        if connus.contains_key(&numero) || deja_la || a_creer {
            continue;
        }
        let (Some(premier), Some(dernier)) = (mois.iter().min().cloned(), mois.iter().max().cloned()) else { continue };
        let sp = SpectacleDesPieces {
            titre: proposee::A_COMPLETER,
            numero_objet: numero.clone(),
            actif: import::derniere_piece::recente(dernier, ctx.aujourdhui)?,
            note: format!("AEM de {} a {} ({} contrat(s))", premier, dernier, mois.len()),
            code_analytique: None,
            titre_propose: None,
            titre_lu_dans: None,
        };
        let (donnees, fautes) = proposee::de(&sp)?;
        let donnees = FicheProposee::Spectacle(donnees);
        let anomalies = verifier_comme_a_l_ecriture(&donnees, &fautes)?;
        let libelle = format!("numéro d'objet {}, sans titre (AEM de {} à {})", numero, premier, dernier);
        reponse.spectacles.push(FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Spectacle), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &donnees));
        ap.a_creer.push(ACreer { rang: Some(reponse.spectacles.len() - 1), donnees, fautes });
        nouvelles_fiches += 1;
    }

    // 8. Les paies et les contrats, bulletin par bulletin, dans l'ordre du temps.
    // Les paies deja connues, par (NIR, debut, fin) : celles des DSN de cet apercu, puis celles de l'historique.
    #[derive(Clone, PartialEq)]
    enum Cible {
        Dsn(usize),
        Historique((Mois, Option<IdSalarie>, CleDePaieVersee)),
    }
    // Les paies de l'historique qu'un bulletin seul a declarees, par leurs dates : une page de bulletin deja reprise y
    // retrouve la sienne.
    let mut index: HashMap<(Nir, socle::date::Periode), Vec<(Mois, CleDePaieVersee, Cible)>> = HashMap::new();
    // LES PAIES DECLAREES, celles des DSN de cet apercu puis celles de l'historique : une page de bulletin complete celle
    // du meme contrat (`ecrite::meme_contrat`, la regle de l'ecriture). (NIR, la paie, sa cible.)
    let mut declarees: Vec<(Nir, PaieLue, Cible)> = Vec::new();
    let mut vus: HashSet<(Mois, Nir, CleDePaieVersee)> = HashSet::new();
    // (mois, NIR, contrat, dates du contrat) d'une paie. Une paie sans NIR ne se rattache a aucun bulletin.
    let reperes = |x: &PaieLue| (x.mois, x.paie.nir.clone(), x.paie.contrat.clone(), x.paie.periode);
    for (k, x) in ap.paies.iter().enumerate() {
        let (mois, Some(nir), contrat, _) = reperes(x) else { continue };
        vus.insert((mois, nir.clone(), contrat));
        declarees.push((nir, x.clone(), Cible::Dsn(k)));
    }
    // Une paie que l'historique tient d'un bulletin seul s'efface devant la DSN qui la declare (la DSN est lue apres le
    // bulletin : l'ordre inverse) : le bulletin complete la ligne DSN, et l'ecriture retire la ligne « bulletin »
    // (`import::ecrite::rapprocher`) : la page cherche d'abord la paie declaree (plus bas).
    for x in &historique_paies {
        let (mois, Some(nir), contrat, periode) = reperes(x) else { continue };
        if !vus.insert((mois.clone(), nir.clone(), contrat.clone())) {
            continue;
        }
        let cle = x.cle();
        if !x.paie.contrat.d_un_bulletin() {
            declarees.push((nir, x.clone(), Cible::Historique(cle)));
            continue;
        }
        if let Some(p) = periode.and_then(|o| o.fermee()) {
            index.entry((nir, p)).or_default().push((mois, contrat, Cible::Historique(cle)));
        }
    }
    /// La paie qu'une page de bulletin dit : une paie declaree (son mois, sa cle), ou, rattachee a aucune, ses dates et le
    /// numero que le bulletin imprime (deux numeros, deux paies ; sans numero, les dates seules).
    #[derive(PartialEq, Eq, Hash)]
    enum PaieDeLaPage {
        Declaree(Mois, CleDePaieVersee),
        Datee(socle::date::Periode, Option<String>),
    }
    /// La premiere page qui dit une paie : ou elle se lit, ses montants, le numero qu'elle imprime.
    struct Prise {
        chemin: CheminRelatif,
        page: usize,
        brut: Montant,
        net: Option<Montant>,
        numero: Option<String>,
        fichier: usize,
    }
    // Deux pages qui disent la meme paie du meme salarie : la premiere.
    let mut prises: HashMap<(Nir, PaieDeLaPage), Prise> = HashMap::new();
    let (mut paies_nouvelles, mut paies_completees) = (0usize, 0usize);
    let mut paies_liste: Vec<PaieLue> = Vec::new();
    let mut contrats_liste: Vec<ContratLu> = Vec::new();
    let mut pages_reprises = 0usize;
    let mut pages_incoherentes = 0usize;
    // LA CONVENTION DE REFERENCE, a laquelle chaque bulletin se compare : celle de la fiche, sinon celle de l'import.
    let mut bulletins_d_une_autre_convention = 0usize;
    for (rang, l) in lus.iter().enumerate() {
        let chemin = chemin_de(l);
        // Ce qui s'ecrit nomme la copie, pas le fichier d'origine (rien de personnel, le meme a l'apercu et a l'import). Un
        // PDF trie a son empreinte, donc sa copie.
        let copie = copie_lue(&tri.fichiers[l.fichier])?;
        let nb_pages = tri.fichiers[l.fichier].pages.len();
        let salarie = cle_de(&l.nir);
        let mut infos = infos_de(l, Some(&salarie));
        // LE BULLETIN D'UN SALARIE RESTE DE COTE (`ecarter_les_sans_nom`) ne se reprend pas : sans sa fiche, il ne se
        // rattache a rien ; il reste dans `import/`.
        if sans_nom.contains(&l.nir) {
            pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort: Sort::Incomplet, raison: SALARIE_SANS_NOM.to_string(), infos, pour_l_editeur: None });
            continue;
        }
        // UNE PAIE IMPORTEE DONT LA CONVENTION DIFFERE DE LA FICHE (ou de celle de l'import) : le bulletin le dit.
        if let (Some(lue), Some(reference)) = (&idcc_lus[rang], &convention) {
            if lue != reference {
                bulletins_d_une_autre_convention += 1;
                infos.avertissements.push(format!("le bulletin imprime la convention {}, la compagnie relève de la {}", lue, reference));
            }
        }
        // UN NUMERO D'OBJET HORS DE SA FORME : la case reste vide, la page le dit.
        infos.avertissements.extend(faute_de_l_objet(&l.b));
        // La paie que la page complete : celle qu'une DSN declare pour le meme contrat (`ecrite::meme_contrat`), sinon celle
        // qu'un bulletin seul a deja reprise aux memes dates ; la plus proche (`ecrite::les_plus_proches`).
        use crate::importation::ecrite::{les_plus_proches, meme_contrat, Proximite, Reperes};
        let (numero, objet) = (l.b.contrat.as_deref().and_then(NumeroContrat::d_une_piece), objet_imprime(&l.b));
        let piece = Reperes { dates: Some(l.b.periode.into()), numero: numero.as_ref(), objet: objet.as_ref(), nature: None, periode_de_paie: true };
        let mut proches: Vec<(Proximite, Mois, (Mois, CleDePaieVersee, Cible))> = declarees
            .iter()
            .filter(|(nir, _, _)| *nir == l.nir)
            .filter_map(|(_, x, cible)| meme_contrat(piece, Reperes::de_la_paie(x)).map(|p| (p, x.mois, (x.mois, x.paie.contrat.clone(), cible.clone()))))
            .collect();
        // Un bulletin qui imprime son numero se reconnait par lui : la paie d'un autre numero est une autre paie, meme aux
        // memes dates.
        let d_un_autre_numero = |cle: &CleDePaieVersee| matches!((cle, &l.b.numero), (CleDePaieVersee::Bulletin(a), Some(b)) if a != b);
        if proches.is_empty() {
            proches = index.get(&(l.nir.clone(), l.b.periode)).into_iter().flatten().filter(|c| !d_un_autre_numero(&c.1)).map(|c| (Proximite::MemesDates, c.0, c.clone())).collect();
        }
        let mois_lus: Vec<String> = proches.iter().map(|c| c.1.to_string()).collect();
        let candidats = les_plus_proches(proches, l.mois);
        if candidats.len() > 1 {
            let raison = format!("plusieurs paies déclarées pour le même contrat ({}) : le bulletin ne se rattache à aucune", mois_lus.join(", "));
            pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort: Sort::Incoherent, raison, infos, pour_l_editeur: None });
            continue;
        }
        let cible = candidats.into_iter().next();
        let ident = (
            l.nir.clone(),
            match &cible {
                Some((mois, contrat, _)) => PaieDeLaPage::Declaree(*mois, contrat.clone()),
                None => PaieDeLaPage::Datee(l.b.periode, l.b.numero.clone()),
            },
        );
        if let Some(Prise { chemin: autre, page, brut, net, numero, fichier }) = prises.get(&ident) {
            // Un net que l'une des deux ne garde pas (une image dont la chaine des nets ne se recoupe pas) ne les departage pas.
            let meme_net = match (net, &l.b.net_a_payer) {
                (Some(a), Some(b)) => a == b,
                (None, _) | (_, None) => true,
            };
            let (sort, raison, pour_l_editeur) = if *brut == l.b.brut && meme_net {
                (Sort::DejaRepris, format!("le même bulletin est déjà lu : {} page {}", autre, page), None)
            } else {
                let deux = DeuxBulletins {
                    paie_declaree: matches!(ident.1, PaieDeLaPage::Declaree(..)),
                    numeros: NumerosImprimes::de(numero.as_deref(), l.b.numero.as_deref()),
                    meme_fichier: *fichier == l.fichier,
                    meme_brut: *brut == l.b.brut,
                    meme_net: net.zip(l.b.net_a_payer).map(|(a, b)| a == b),
                };
                (
                    Sort::Incoherent,
                    format!("un autre bulletin ({} page {}) donne d'autres montants pour la même paie : seul celui-là est repris", autre, page),
                    Some(PourLEditeur::DeuxBulletins(deux)),
                )
            };
            pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort, raison, infos, pour_l_editeur });
            continue;
        }
        let lignes = match lignes_imprimees(&l.b, ctx.lu.catalogues())? {
            Ok(x) => x,
            Err(raison) => {
                pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort: Sort::Incomplet, raison, infos, pour_l_editeur: None });
                continue;
            }
        };
        prises.insert(ident, Prise { chemin: chemin.clone(), page: l.page, brut: l.b.brut, net: l.b.net_a_payer, numero: l.b.numero.clone(), fichier: l.fichier });

        // La paie.
        let (mut ligne, source, avant): (PaieLue, Attestant, Option<PaieLue>) = match &cible {
            Some((_, _, Cible::Dsn(k))) => {
                let x = ap.paies[*k].clone();
                let avant = hist_par_cle.get(&x.cle()).cloned();
                (x, Attestant::Piece(Source::Dsn), avant)
            }
            Some((_, _, Cible::Historique(c))) => {
                let x = hist_par_cle[c].clone();
                (x.clone(), Attestant::Historique, Some(x))
            }
            None => {
                let contrat = match &l.b.numero {
                    Some(n) => CleDePaieVersee::Bulletin(n.clone()),
                    None => CleDePaieVersee::Copie { fichier: copie.clone(), page: (nb_pages > 1).then_some(l.page as u64) },
                };
                let mut paie = PaieVersee::vide(contrat);
                (paie.nir, paie.periode, paie.fichier) = (Some(l.nir.clone()), Some(l.b.periode.into()), Some(copie.clone()));
                let x = PaieLue { mois: l.mois, salarie: salarie.clone(), paie };
                let avant = hist_par_cle.get(&x.cle()).cloned();
                (x, Attestant::Piece(Source::Bulletin), avant)
            }
        };
        let mut ecarts = completer(&mut ligne.paie, &l.b, lignes, &copie, l.page, convention_des(&[rang]).as_ref())?;
        // Le contrat que le bulletin atteste ; celui d'un permanent ne compte que son mois : ses heures, ses cachets et
        // ses jours sont ceux de la paie de ce mois (le contrat entier n'en garde pas : `import::ecrite`).
        let atteste = l.compteurs.as_ref().map_err(|m| m.clone().reformuler(|p| format!("ses compteurs ne se lisent pas ({})", p))).and_then(|c| contrat_du_bulletin(&l.b, l.page, c, &salarie, &copie));
        let remplace = atteste.is_ok() && !marque_d_intermittent(&l.b);
        let mut d_activite = ecarts_d_activite(&ligne.paie, &l.b, l.compteurs.as_ref().ok(), remplace)?;
        ligne.paie.activite_du_bulletin = match &l.compteurs {
            Ok(c) if !remplace => {
                // Ce que la compagnie a deja choisi pour cette paie.
                let retenue = avant.as_ref().and_then(|a| a.paie.activite_du_bulletin).is_some_and(|a| a.retenue);
                let compte = engagement::importe::ActiviteDuMois { cachets: c.cachets, heures: c.heures, jours: c.jours };
                engagement::importe::ActiviteDuBulletin::qui_differe(&ligne.paie, compte, retenue)
            }
            _ => None,
        };
        let un_choix = ligne.paie.activite_du_bulletin.is_some();
        // Ce que la compagnie a choisi se dit retenu, comme il l'est.
        if ligne.paie.activite_du_bulletin.is_some_and(|a| a.retenue) {
            d_activite.iter_mut().filter(|e| e.0.d_activite()).for_each(|e| e.2 = true);
        }
        ecarts.extend(d_activite);
        if let (Ok((compte, _)), true) = (&atteste, remplace) {
            (ligne.paie.heures, ligne.paie.cachets, ligne.paie.jours) = (Some(compte.heures), Some(compte.cachets), Some(compte.jours));
        }
        let etat_paie = if avant.as_ref().map(PaieLue::sans_date_d_import) == Some(ligne.sans_date_d_import()) {
            EtatPaie::Deja
        } else if source == Attestant::Piece(Source::Bulletin) {
            EtatPaie::Nouvelle
        } else {
            EtatPaie::Completee
        };
        match &cible {
            Some((_, _, Cible::Dsn(k))) => ap.paies[*k] = ligne.clone(),
            _ if etat_paie != EtatPaie::Deja => ap.paies.push(ligne.clone()),
            _ => {}
        }
        if etat_paie != EtatPaie::Deja {
            paies_liste.push(ligne.clone());
            if etat_paie == EtatPaie::Nouvelle {
                paies_nouvelles += 1;
            } else {
                paies_completees += 1;
            }
        }
        let mut phrases: Vec<String> = vec![match (etat_paie, source) {
            (EtatPaie::Deja, _) => "paie déjà dans l'historique".to_string(),
            (EtatPaie::Nouvelle, _) => "paie nouvelle : aucune DSN ne la déclare".to_string(),
            (_, Attestant::Piece(Source::Dsn)) => format!("complète la paie déclarée en DSN ({})", ligne.mois),
            _ => format!("complète la paie de l'historique ({})", ligne.mois),
        }];
        if !ecarts.is_empty() {
            let gagnants: Vec<&str> = ecarts.iter().filter(|e| e.2).map(|e| e.0.dit()).collect();
            let notes: Vec<&str> = ecarts.iter().filter(|e| !e.2).map(|e| e.0.dit()).collect();
            if !gagnants.is_empty() {
                phrases.push(format!("le bulletin est retenu pour : {}", gagnants.join(", ")));
            }
            if !notes.is_empty() {
                phrases.push(format!("{} est retenu{} pour : {}", source.dans_une_phrase(), if source == Attestant::Piece(Source::Dsn) || source == Attestant::Piece(Source::Aem) { "e" } else { "" }, notes.join(", ")));
            }
            infos.ecarts = ecarts.into_iter().map(|(champ, avant, gagne, apres)| EcartPaie::new(champ, source, avant, gagne, un_choix && champ.d_activite(), apres)).collect();
        }
        infos.paie = Some(etat_paie);

        // Le contrat atteste.
        let etat_contrat = match atteste {
            Err(m) => {
                phrases.push(format!("contrat non repris : {}", m.phrase));
                EtatContrat::Inconnu
            }
            Ok((compte, ligne_contrat)) => {
                // LE BULLETIN EST LA PIECE DE PAIE : un contrat d'AEM aux memes dates qui compte autre chose
                // s'efface devant le sien (`import::attestes`) ; un autre contrat atteste reste, et l'ecart se dit.
                // Un autre bulletin est une autre paie : il ne l'atteste pas (`Atteste::d_un_autre_bulletin`).
                let pareils: Vec<_> = registre
                    .pareils(&l.nir, &l.b.periode, ligne_contrat.contrat.numero_objet.as_ref(), ligne_contrat.contrat.nature, Source::Bulletin)
                    .into_iter()
                    .filter(|a| !a.d_un_autre_bulletin(&ligne_contrat.contrat))
                    .collect();
                // Le brut que le bulletin lu dit (un nombre de sa lecture) : sa porte.
                let le_sien = (Some(compte.heures), Some(compte.cachets), Some(compte.jours), Some(compte.brut));
                let en_mots = import::attestes::en_mots(le_sien.0, le_sien.1, le_sien.2, le_sien.3);
                if let Some(a) = pareils.iter().find(|a| a.compte() == le_sien) {
                    registre.confirmer(a, &ligne_contrat.contrat);
                    phrases.push("contrat déjà attesté".into());
                    EtatContrat::Deja
                } else if let Some(a) = pareils.iter().find(|a| a.contrat().atteste_par != Attestation::Aem) {
                    phrases.push(format!(
                        "un contrat attesté aux mêmes dates ({}) porte d'autres compteurs : il est gardé, celui du bulletin n'est pas ajouté (le contrat attesté dit {}, le bulletin {})",
                        a.d_ou(),
                        a.en_mots(),
                        en_mots
                    ));
                    infos.contrat_bulletin = Some(ligne_contrat);
                    EtatContrat::Ecart
                } else if pareils.len() > 1 {
                    // Plusieurs AEM aux memes dates : le bulletin ne dit pas de laquelle il est la paie ; elles sont
                    // gardees, et le sien n'est pas ajoute a cote (`import::attestes::Registre::ajouter`).
                    phrases.push(format!(
                        "plusieurs contrats attestés aux mêmes dates ({}) portent d'autres compteurs : ils sont gardés, celui du bulletin n'est pas ajouté (le bulletin dit {})",
                        pareils.iter().map(|a| a.d_ou()).collect::<Vec<_>>().join(", "),
                        en_mots
                    ));
                    infos.contrat_bulletin = Some(ligne_contrat);
                    EtatContrat::Ecart
                } else {
                    phrases.push("contrat attesté ajouté".into());
                    contrats_liste.push(ligne_contrat.clone());
                    phrases.extend(registre.ajouter(&l.nir, ligne_contrat, l.b.periode, Source::Bulletin, BlocDImport::Bulletins)?);
                    EtatContrat::Nouveau
                }
            }
        };
        infos.contrat = Some(etat_contrat);
        // Les avertissements des compteurs lus ; des compteurs qui ne se lisent pas n'en ont pas : leur refus, le contrat
        // atteste le dit (`atteste`, plus haut).
        infos.compteurs = l.compteurs.iter().flat_map(|c| c.avertissements.iter().cloned()).collect();
        let inconnus: Vec<String> = l
            .b
            .avertissements
            .iter()
            .filter_map(|a| match a {
                bulletin_lu::Avertissement::LibelleInconnu(l) => Some(format!("« {} »", l)),
                bulletin_lu::Avertissement::Incoherence(_) | bulletin_lu::Avertissement::Colonne(_) | bulletin_lu::Avertissement::Lecture(_) => None,
            })
            .collect();
        let sort = if etat_paie == EtatPaie::Deja && etat_contrat != EtatContrat::Nouveau {
            Sort::DejaRepris
        } else if !inconnus.is_empty() {
            phrases.push(format!("sans rubrique du catalogue, gardé tel quel : {}", inconnus.join(", ")));
            Sort::LibelleInconnu
        } else {
            Sort::Repris
        };
        if sort != Sort::DejaRepris {
            pages_reprises += 1;
            if !l.incoherences.is_empty() {
                pages_incoherentes += 1;
            }
        }
        if !l.incoherences.is_empty() {
            phrases.push(format!("le bulletin fait foi, ses montants imprimés sont repris malgré : {}", l.incoherences.join(" ; ")));
            infos.avertissements.extend(l.incoherences.iter().cloned());
        }
        pages.entry(l.fichier).or_default().push(PageCr { page: l.page, sort, raison: phrases.join(" ; "), infos, pour_l_editeur: None });
    }

    // 8b. Les contrats des certificats Congés Spectacles et des AEM en PDF, les AEM d'abord (elles disent les heures, les
    // cachets et les jours a part, et le brut au centime). Le registre dit si le contrat est deja atteste
    // (`import::attestes`) : la piece le confirme alors, n'ajoute rien, et l'ecart de brut, de jours ou de cachets se
    // note. Une paie declaree aux memes dates, sans contrat atteste (une DSN seule), recoit le sien ; une paie declaree
    // a d'autres dates qui les chevauchent ne se rattacherait a aucun contrat : celui de la piece n'est pas ajoute.
    let declarees_dates: Vec<(Nir, PeriodeOuverte)> =
        ap.paies.iter().chain(historique_paies.iter()).filter_map(|x| Some((x.paie.nir.clone()?, x.paie.periode?))).collect();
    // Un compte ou une date d'une paie, dans une phrase : dite telle quand la piece ne la dit pas.
    let dit = |x: Option<String>| match x {
        Some(t) => t,
        None => "(non dit)".to_string(),
    };
    let (mut certificats_confirmes, mut aem_confirmees) = (0usize, 0usize);
    let ordre: Vec<&Attestee> = certificats.iter().filter(|c| c.aem.is_some()).chain(certificats.iter().filter(|c| c.aem.is_none())).collect();
    for cl in ordre {
        let c = &cl.c;
        let est_aem = cl.aem.is_some();
        let (Some(nir), Some(periode), Some(brut)) = (&c.identite.nir, c.periode, c.brut) else { continue };
        let (debut, fin) = (periode.debut(), periode.fin());
        let nom = cl.nom();
        let du_au = format!("du {} au {}", debut.jj_mm_aaaa(), fin.jj_mm_aaaa());
        let mut infos = InfosPage { periode: Some(periode), mois: cl.mois(), ..InfosPage::default() };
        if est_aem {
            infos.aem = c.numero.clone();
        } else {
            infos.certificat = c.numero.clone();
        }
        // LA PIECE D'UN SALARIE RESTE DE COTE (`ecarter_les_sans_nom`) n'atteste rien : sans sa fiche, son contrat ne se
        // rattache a rien ; elle reste dans `import/`.
        if sans_nom.contains(nir) {
            pages.entry(cl.fichier).or_default().push(PageCr { page: c.page, sort: Sort::Incomplet, raison: SALARIE_SANS_NOM.to_string(), infos, pour_l_editeur: None });
            continue;
        }
        // Le nom de la copie de la piece ; un PDF trie a son empreinte, donc sa copie.
        let copie = copie_lue(&tri.fichiers[cl.fichier])?;
        // UN CERTIFICAT DEJA REPRIS SE RELIT : le contrat qu'il a fait entrer se reecrit comme le certificat se lit
        // maintenant (`Registre::relire_le_certificat`).
        if !est_aem {
            let statut = statut_de(ctx, &par_nir, &ap.a_creer, nir, c, convention.as_ref())?;
            // Sans statut, il ne se relit pas : la suite le dit (`contrat_du_certificat`).
            if let Ok((frais, _)) = contrat_du_certificat(c, statut, cle_de(nir), &copie) {
                if let Some(phrase) = registre.relire_le_certificat(nir, &frais, periode)? {
                    infos.contrat = Some(EtatContrat::Nouveau);
                    pages.entry(cl.fichier).or_default().push(PageCr { page: c.page, sort: Sort::Repris, raison: format!("{} {} : {}", nom, du_au, phrase), infos, pour_l_editeur: None });
                    continue;
                }
            }
        }
        let pareils = registre.pareils(nir, &periode, cl.objet(), Some(NATURE_ATTESTEE), cl.piece());
        // UN CERTIFICAT DONT D'AUTRES PIECES N'ATTESTENT QUE DES MOIS (un bulletin, une AEM, chacun le sien) atteste seul
        // ses autres mois (`attestes::reste_du_certificat`) ; un certificat deja repris ne se reprend pas deux fois.
        let mut reste: Option<(ContratLu, Periode)> = None;
        let mut sans_reste: Option<String> = None;
        if !est_aem && !pareils.is_empty() && !pareils.iter().any(Atteste::de_certificat) {
            let statut = statut_de(ctx, &par_nir, &ap.a_creer, nir, c, convention.as_ref())?;
            match contrat_du_certificat(c, statut, cle_de(nir), &copie) {
                Ok((ligne, _)) => match registre.reste_du_certificat(nir, &ligne, periode, &pareils)? {
                    Reste::Rien => {}
                    Reste::Seul(l, p) => reste = Some((l, p)),
                    Reste::NeSeComptePas(m) => sans_reste = Some(m),
                },
                Err(m) => sans_reste = Some(m.phrase),
            }
        }
        if !pareils.is_empty() && reste.is_none() {
            if est_aem {
                aem_confirmees += 1;
            } else {
                certificats_confirmes += 1;
            }
            let mut sources: Vec<String> = pareils.iter().map(Atteste::d_ou).collect();
            sources.dedup();
            let mut phrases = vec![format!("{} {} : le contrat est déjà attesté ({}), rien n'est ajouté", nom, du_au, sources.join(", "))];
            phrases.extend(sans_reste);
            // L'ecart, quand les contrats confirmes tiennent dans les dates de la piece (un certificat coupe au 31 mars
            // n'en porte qu'une part).
            if pareils.iter().all(|a| a.tient_dans(&periode)) {
                let somme: Option<Montant> = pareils.iter().map(|a| a.contrat().brut).try_fold(Montant::ZERO, |s, b| b.map(|b| s + b));
                let (cachets, jours): (Option<Cachets>, Option<Jours>) = (pareils.iter().map(|a| a.contrat().cachets).sum(), pareils.iter().map(|a| a.contrat().jours).sum());
                fn n<G: socle::grandeurs::Grandeur>(x: Option<G>) -> String {
                    match x {
                        Some(g) => socle::texte::virgule(g),
                        None => "(non dit)".to_string(),
                    }
                }
                match &cl.aem {
                    Some(a) => {
                        if let Some(s) = somme.filter(|s| *s != brut) {
                            phrases.push(format!("écart noté : l'{} dit {} de brut, les contrats {}", cl.nom(), euros(brut), euros(s)));
                        }
                        // Les jours, l'AEM ne les dit que si sa colonne se lit : seuls ceux qu'elle dit se comparent.
                        if Some(a.cachets()) != cachets || a.jours.is_some_and(|j| Some(j) != jours) {
                            phrases.push(format!(
                                "écart noté : l'{} dit {} cachets et {} jours, les contrats {} cachets et {} jours",
                                cl.nom(),
                                n(Some(a.cachets())),
                                n(a.jours),
                                n(cachets),
                                n(jours)
                            ));
                        }
                    }
                    None => {
                        if let Some(s) = somme {
                            // Le certificat ecrit son brut a l'euro (`Montant::a_l_euro`, son ecriture) : la somme s'y compare ainsi.
                            if s.a_l_euro() != brut {
                                phrases.push(format!("écart noté : le certificat dit {} de brut, les contrats {}", euros(brut), euros(s)));
                            }
                        }
                        // Le nombre du certificat dit des jours ou des cachets (sa case n'a qu'une colonne) : il se compare
                        // aux cachets et aux jours des contrats.
                        if let Some(lu) = c.nombre.filter(|l| cachets != Some(l.cachets) && jours != Some(l.jours)) {
                            phrases.push(format!("écart noté : le certificat dit {} jours ou cachets, les contrats {} cachets et {} jours", lu.dit(), n(cachets), n(jours)));
                        }
                    }
                }
            }
            infos.contrat = Some(EtatContrat::Deja);
            pages.entry(cl.fichier).or_default().push(PageCr { page: c.page, sort: Sort::DejaRepris, raison: phrases.join(" ; "), infos, pour_l_editeur: None });
            continue;
        }
        // Le reste d'un certificat : ses dates et ses compteurs sont ceux du reste.
        let (dates, du_au) = match &reste {
            Some((_, r)) => {
                let mut sources: Vec<String> = pareils.iter().map(Atteste::d_ou).collect();
                sources.dedup();
                let du_au = format!("{} (attesté ailleurs pour ses autres mois : {}) : le reste, du {} au {},", du_au, sources.join(", "), r.debut().jj_mm_aaaa(), r.fin().jj_mm_aaaa());
                (*r, du_au)
            }
            None => (periode, du_au),
        };
        let autres: Vec<String> = declarees_dates
            .iter()
            .filter(|p| &p.0 == nir && p.1.croise(&dates).is_some() && p.1.fermee() != Some(dates))
            .map(|p| format!("du {} au {}", p.1.debut().iso(), dit(p.1.fin().map(|j| j.iso()))))
            .collect();
        if !autres.is_empty() {
            let raison = format!(
                "{} {} : une paie déclarée de ce salarié couvre d'autres dates ({}) ; le contrat de la pièce ne se rattacherait à aucune, il n'est pas ajouté",
                nom,
                du_au,
                autres.join(", ")
            );
            infos.contrat = Some(EtatContrat::Ecart);
            pages.entry(cl.fichier).or_default().push(PageCr { page: c.page, sort: Sort::DejaRepris, raison, infos, pour_l_editeur: None });
            continue;
        }
        let est_reste = reste.is_some();
        let lu = match (&cl.aem, reste) {
            (Some(a), _) => contrat_de_l_aem(a, cle_de(nir), &copie),
            (None, Some((l, _))) => {
                let quoi = match (l.contrat.cachets, l.contrat.jours) {
                    (Some(n), _) if n > Cachets::ZERO => format!("{} cachet(s)", socle::texte::virgule(n)),
                    (_, Some(n)) => format!("{} jour(s)", socle::texte::virgule(n)),
                    _ => "ni cachet ni jour".to_string(),
                };
                let brut_reste: String = l.contrat.brut.map(|b| format!(", {} de brut", euros(b))).into_iter().collect();
                Ok((l, format!("{}{} : ce que dit le certificat moins ce que disent les autres pièces ; son brut, {}, est arrondi à l'euro", quoi, brut_reste, euros(brut))))
            }
            (None, None) => {
                let statut = statut_de(ctx, &par_nir, &ap.a_creer, nir, c, convention.as_ref())?;
                contrat_du_certificat(c, statut, cle_de(nir), &copie)
            }
        };
        match lu {
            Err(raison) => {
                infos.contrat = Some(EtatContrat::Inconnu);
                pages.entry(cl.fichier).or_default().push(PageCr { page: c.page, sort: Sort::Incomplet, raison: format!("{} {} : {}", nom, du_au, raison.phrase), infos, pour_l_editeur: None });
            }
            Ok((ligne, quoi)) => {
                infos.contrat = Some(EtatContrat::Nouveau);
                let raison = if est_aem {
                    format!("{} {} : contrat attesté ajouté ({}, {} de brut)", nom, du_au, quoi, euros(brut))
                } else if est_reste {
                    format!("certificat Congés Spectacles {} contrat attesté ajouté ({}) ; les heures, que le certificat ne porte pas, n'y sont pas", du_au, quoi)
                } else {
                    format!("certificat Congés Spectacles {} : contrat attesté ajouté ({}, {} de brut arrondi à l'euro) ; les heures, que le certificat ne porte pas, n'y sont pas", du_au, quoi, euros(brut))
                };
                let bloc = if est_aem { BlocDImport::AemPdf } else { BlocDImport::Certificats };
                let raison = std::iter::once(raison).chain(registre.ajouter(nir, ligne, dates, cl.piece(), bloc)?).collect::<Vec<_>>().join(" ; ");
                pages.entry(cl.fichier).or_default().push(PageCr { page: c.page, sort: Sort::Repris, raison, infos, pour_l_editeur: None });
            }
        }
    }

    // 9. Le compte rendu, fichier par fichier.
    let mut fichiers: Vec<FichierVu> = Vec::new();
    let mut copies: BTreeMap<usize, NomDeFichier> = BTreeMap::new();
    for (i, f) in tri.fichiers.iter().enumerate() {
        // Ce que le tri dit du fichier ; ce qu'il en dit sans raison, sa sorte.
        let tri_raison = match &f.raison {
            Some(r) => r.clone(),
            None => format!("fichier {}", f.sorte.nom()),
        };
        let mut ps: Vec<PageVu> = Vec::new();
        let sans_texte = sans_mots.get(&i).map(|r| (Sort::SansTexte, r.clone())).or_else(|| contrats.get(&i).map(|r| (Sort::Contrat, r.clone())));
        let (sort, raison): (Sort, String) = match (sans_texte, f.sorte) {
            (Some(s), _) => s,
            // Chaque DSN et chaque AEM du dossier a son sort (`sorts_export`).
            (None, Sorte::Dsn | Sorte::Aem) => match sorts_export.get(&i) {
                Some(s) => s.clone(),
                None => (Sort::NonReconnu, format!("{} que l'import n'a pas lue", f.sorte.nom())),
            },
            // Une piece en image dont aucun mot n'est range (le geste « Lire les pièces scannées » ne l'a pas lue) reste sans
            // texte : elle attend qu'on la lise. Un PDF sans aucune page n'a rien a lire (`importation::lecture`) : il n'est
            // pas reconnu, plus bas.
            (None, Sorte::PdfSansTexte) if !pages.contains_key(&i) && !f.pages.is_empty() => (Sort::SansTexte, tri_raison),
            (None, Sorte::Contrat) => (Sort::Contrat, tri_raison),
            (None, Sorte::Archive) => (Sort::Archive, tri_raison),
            (None, Sorte::Doublon) => (Sort::Doublon, tri_raison),
            (None, Sorte::Autre) if !pages.contains_key(&i) => (Sort::NonReconnu, tri_raison),
            (None, Sorte::ArchiveTropProfonde | Sorte::Illisible) => (Sort::NonReconnu, tri_raison),
            (None, Sorte::PdfTexte | Sorte::PdfSansTexte | Sorte::Autre) => match illisibles.get(&i) {
                Some(m) => (Sort::NonReconnu, m.clone()),
                None => {
                    let mut lues: Vec<PageCr> = pages.remove(&i).into_iter().flatten().collect();
                    lues.sort_by_key(|p| p.page);
                    // Le pire sort de ses pages ; mais un fichier dont une page est prise est repris, et ses pages non lues
                    // se disent une a une : son sort est le pire de ce qu'il a pris ou laisse expres. Un PDF sans page lue
                    // n'est pas reconnu.
                    let prise = lues.iter().any(|p| matches!(p.sort, Sort::Repris | Sort::LibelleInconnu | Sort::DejaRepris));
                    let sort = match Sort::GRAVITE.iter().filter(|g| !(prise && g.non_repris())).find(|g| lues.iter().any(|p| p.sort == **g)) {
                        Some(g) => *g,
                        None => Sort::NonReconnu,
                    };
                    let raison = match lues.as_slice() {
                        [] => "PDF sans page".to_string(),
                        [p] => p.raison.clone(),
                        _ if lues.iter().all(|q| matches!(q.pour_l_editeur, Some(PourLEditeur::Lecteur(_)))) => DOCUMENT_NON_LU.to_string(),
                        _ => {
                            let par: Vec<String> = Sort::GRAVITE
                                .iter()
                                .filter_map(|g| Some(lues.iter().filter(|p| p.sort == *g).count()).filter(|n| *n > 0).map(|n| format!("{} {}", n, g.en_mots().1)))
                                .collect();
                            format!("{} pages : {}", lues.len(), par.join(", "))
                        }
                    };
                    ps = lues.into_iter().map(|p| PageVu::new(p.page, p.sort, p.raison, p.infos, p.pour_l_editeur)).collect();
                    (sort, raison)
                }
            },
        };
        // Ce que l'import copie dans `historique/bulletins/` : une DSN ou une AEM lue, un PDF dont une page au moins est
        // reprise (ou l'a deja ete). Une DSN dont les paies sont deja faites ici se copie aussi : ce qu'elle dit d'autre (la
        // configuration, une fiche) se prend a l'ecriture, qui la relit.
        let repris = match f.sorte {
            Sorte::Dsn => matches!(sort, Sort::Repris | Sort::DejaRepris | Sort::DejaSaisi),
            Sorte::Aem => matches!(sort, Sort::Repris | Sort::DejaRepris),
            Sorte::PdfTexte | Sorte::PdfSansTexte | Sorte::Autre => ps.iter().any(|p| matches!(p.sort, Sort::Repris | Sort::LibelleInconnu | Sort::DejaRepris)),
            Sorte::Contrat | Sorte::Archive | Sorte::ArchiveTropProfonde | Sorte::Doublon | Sorte::Illisible => false,
        };
        let copie = nom_copie(f)?.filter(|_| repris);
        if let Some(c) = &copie {
            copies.insert(i, c.clone());
        }
        fichiers.push(FichierVu {
            chemin: f.chemin.clone(),
            sorte: f.sorte.nom(),
            pages: ps,
            sort,
            raison,
            doublon_de: f.doublon_de.clone(),
            archive: f.archive.clone(),
            mois: f.mois.clone(),
            de_dit: None,
        });
    }
    // CE QUI N'EST PAS REPRIS, pour l'encart : chaque fichier et sa raison ; un import qui en laisse se rejoue.
    let non_repris: Vec<NonReprisVu> =
        fichiers.iter().filter(|f| f.sort.non_repris()).map(|f| NonReprisVu { chemin: f.chemin.clone(), sort: f.sort, raison: f.raison.clone() }).collect();
    reponse.tri = TriVu {
        fichiers,
        non_repris: (!non_repris.is_empty()).then_some(NonRepris { fichiers: non_repris, phrase: REESSAYER }),
        mises_de_cote: tri.mises_de_cote.iter().map(import::tri::MiseDeCote::dit).collect(),
    };
    let pages_lues = PagesDUnFichier::ensemble(pages_des_fichiers.values());
    reponse.bulletins = BlocBulletins {
        pages: pages_lues.pages,
        lus: pages_lues.par_logiciel.values().sum(),
        repris: pages_reprises,
        periode: pages_lues.lue,
        fiches_a_creer: nouvelles_fiches,
        contrats_nouveaux: contrats_liste.len(),
        paies_nouvelles,
        paies_completees,
        dit: None,
    };
    // LES CERTIFICATS ET LES AEM EN PDF, chacun son bloc : combien, de quand a quand, ce qu'ils ajoutent ; et, pour une
    // fiche qu'ils creent, ce qu'aucune de ces pieces ne porte et qui reste a saisir (la fiche dit elle-meme ses cases
    // obligatoires vides). L'AEM dit la date de naissance ; le certificat, non.
    let certificat_tait = vec![
        "le compte bancaire",
        "le taux de prélèvement à la source",
        "la date et la commune de naissance (le NIR ne dit que l'année, le mois et le département)",
    ];
    let aem_tait = vec!["le compte bancaire", "le taux de prélèvement à la source", "la commune de naissance"];
    for (bloc, source, confirmes, tait) in [
        (BlocDImport::Certificats, Source::Certificat, certificats_confirmes, certificat_tait),
        (BlocDImport::AemPdf, Source::Aem, aem_confirmees, aem_tait),
    ] {
        let ajoutes = registre.lignes(bloc);
        let siennes: Vec<&Attestee> = certificats.iter().filter(|c| c.piece() == source).collect();
        if siennes.is_empty() {
            continue;
        }
        // Ce que la piece tait reste a saisir dans chaque fiche qu'elle a creee ; aucune fiche creee, rien.
        let reste: Vec<&'static str> = if salaries_certificats.get(&source).is_some_and(|n| *n > 0) { tait } else { Vec::new() };
        let lu = BlocPieces {
            lus: siennes.len(),
            periode: siennes.iter().filter_map(|c| c.c.periode).reduce(|a, b| a.avec(&b)),
            contrats_nouveaux: ajoutes.len(),
            confirmes,
            fiches_a_creer: fiches_certificats.iter().filter(|(s, _)| **s == source).map(|(_, n)| *n).sum(),
            reste_a_saisir: reste,
            dit: String::new(),
        };
        match bloc {
            BlocDImport::Certificats => reponse.certificats = Some(lu),
            BlocDImport::AemPdf => reponse.aem_pdf = Some(lu),
            BlocDImport::Declarations | BlocDImport::Bulletins => unreachable!("la boucle ne nomme que les certificats et les AEM"),
        }
    }
    if bulletins_d_une_autre_convention > 0 {
        let reference: String = convention.iter().map(|c| format!(" ({})", c)).collect();
        reponse.avertissements.push(format!(
            "{} une autre convention collective que celle de la compagnie{} : la fiche Employeur n'en porte qu'une, à vérifier ; le compte rendu dit lesquels, page par page.",
            socle::ecran::compte(bulletins_d_une_autre_convention, "bulletin imprime", "bulletins impriment"), reference
        ));
    }
    if pages_incoherentes > 0 {
        reponse.avertissements.push(format!(
            "{} pas sur les totaux imprimés (brut, net) : le bulletin fait foi, ses montants imprimés sont repris tels quels ; le compte rendu dit l'écart, page par page.",
            socle::ecran::compte(pages_incoherentes, "bulletin ne retombe", "bulletins ne retombent")
        ));
    }
    // UN CONTRAT QUE LA DSN DECLARE SANS SES NETS (`routes::import::SansNets`) : son bulletin, lu ici ou deja
    // repris, les donne ; sinon l'apercu le dit, contrat par contrat.
    for s in &ap.sans_nets {
        let ligne = ap.paies.iter().find(|x| x.mois == s.mois && x.paie.nir == s.nir && x.paie.contrat.numero_declare() == Some(&s.contrat));
        let dates = ligne.map(|x| x.paie.periode);
        let complete = ligne.is_some_and(|x| x.paie.bulletin.is_some())
            || historique_paies.iter().any(|h| {
                h.mois == s.mois
                    && h.paie.nir == s.nir
                    && h.paie.bulletin.is_some()
                    && (h.paie.contrat.numero_declare() == Some(&s.contrat) || (h.paie.contrat.d_un_bulletin() && Some(h.paie.periode) == dates))
            });
        if !complete {
            reponse.avertissements.push(s.phrase());
        }
    }
    reponse.contrats_nouveaux = registre.nombre(BlocDImport::Declarations);
    reponse.rien_a_faire = reponse.rien_a_faire
        && nouvelles_fiches == 0
        && ap.a_completer.is_empty()
        && registre.retenus.is_empty()
        && paies_nouvelles == 0
        && paies_completees == 0;
    reponse.avertissements.extend(registre.muets.iter().cloned());
    ap.contrats_attestes = registre.retenus;
    ap.contrats_changes = registre.changes;
    ap.reponse = reponse;
    Ok(DossierLu { ap, tri, copies, reference, a_dire })
}

/// Ce que la page dit d'elle-meme dans le compte rendu.
fn infos_de(l: &Lu, salarie: Option<&Option<IdSalarie>>) -> InfosPage {
    InfosPage {
        logiciel: l.b.logiciel.clone(),
        numero: l.b.numero.clone(),
        salarie: salarie.cloned(),
        periode: Some(l.b.periode),
        mois: Some(l.mois),
        ..InfosPage::default()
    }
}

/// La piece `piece` donne-t-elle son matricule a la fiche neuve du salarie `nir` ? La premiere qui le porte le garde
/// (`Apercu::matricules_lus_dans`).
fn noter_le_matricule(a_creer: &[ACreer], lus_dans: &mut HashMap<Option<Nir>, Source>, nir: &Nir, piece: Source) {
    let porte = rang_a_creer(a_creer, NomDeFiche::Salarie, Some(nir))
        .and_then(|i| a_creer[i].donnees.salarie())
        .is_some_and(|s| s.code_salarie.as_ref().is_some_and(|m| !m.trim().is_empty()));
    if porte {
        lus_dans.entry(Some(nir.clone())).or_insert(piece);
    }
}

/// Le rang dans `a_creer` de la fiche `nom` que l'import cree pour le NIR `nir` ; sans NIR, la premiere de ce nom.
fn rang_a_creer(a_creer: &[ACreer], nom: NomDeFiche, nir: Option<&Nir>) -> Option<usize> {
    a_creer.iter().enumerate().filter(|(_, a)| a.donnees.nom() == nom).find(|(_, a)| nir.is_none() || a.nir() == nir).map(|(i, _)| i)
}

/// Une fiche que l'import cree des DSN (`a_creer` ; un salarie par son NIR, ou l'entreprise), completee de ce que les
/// bulletins impriment et qu'elle n'a pas ; ses anomalies se refont (les fautes de cette piece comprises : elles se
/// redemandent tant que leur case reste vide), et la reponse montre la fiche completee.
fn completer_a_creer<F: SorteDeFiche>(a_creer: &mut [ACreer], reponse: &mut Importation, nir: Option<&Nir>, proposees: &F::Plate, fautes: Vec<FauteDeCase>) -> R<()> {
    let Some(i) = rang_a_creer(a_creer, F::NOM, nir) else {
        return Ok(());
    };
    let a = &mut a_creer[i];
    let nom = a.donnees.nom();
    let Some(donnees) = F::de_la_proposee(&mut a.donnees) else { return Err(import::proposee::deux_sortes(F::NOM, nom)) };
    let mut champs = completer::champs_a_completer::<F>(donnees, proposees)?;
    champs.fondre(&lisibles_de_la_piece_sur::<F>(donnees, proposees)?);
    if champs.est_vide() && fautes.is_empty() {
        return Ok(());
    }
    donnees.fondre(&champs);
    a.fautes.extend(fautes);
    let anomalies = verifier_comme_a_l_ecriture(&a.donnees, &a.fautes)?;
    let entree = match (F::NOM, a.rang) {
        (NomDeFiche::Entreprise, _) => reponse.entreprise.as_mut(),
        (_, Some(i)) => reponse.salaries.get_mut(i),
        _ => None,
    };
    if let Some(e) = entree {
        e.poser(&a.donnees, anomalies);
    }
    Ok(())
}

/// L'entreprise que l'import cree des pieces (`origine` : la piece qui la donne, quand ce n'est ni une DSN ni un
/// bulletin), sous le nom que la personne lui a donne.
fn creer_l_entreprise(ctx: &Contexte, a_creer: &mut Vec<ACreer>, reponse: &mut Importation, mut e: ChampsEntreprise, fautes: Vec<FauteDeCase>, origine: Option<Origine>) -> R<()> {
    ri::garder_le_nom(ctx, &mut e);
    let libelle = match e.raison_sociale.en_texte() {
        Some(r) => r,
        None => "L'employeur, sans raison sociale".to_string(),
    };
    let e = FicheProposee::Entreprise(e);
    let anomalies = verifier_comme_a_l_ecriture(&e, &fautes)?;
    let mut entree = FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Entreprise), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &e);
    entree.lu_dans = origine;
    reponse.entreprise = Some(entree);
    a_creer.push(ACreer { rang: None, donnees: e, fautes });
    Ok(())
}

/// Le libelle d'un salarie qu'une fiche proposee nomme : son nom, puis son prenom en capitales initiales.
fn libelle_propose(f: &ChampsSalarie) -> String {
    [f.nom.en_texte(), ri::titre_de(f.prenom.portee())].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// La fiche existante `cle` de la liste, ajoutee (`libelle`) si la reponse ne la porte pas encore.
fn fiche_existante<'a>(liste: &'a mut Vec<FicheImportee>, fiche: &FicheNommee, libelle: impl FnOnce() -> String) -> &'a mut FicheImportee {
    let rang = match liste.iter().position(|e| e.fiche.nommee() == Some(fiche)) {
        Some(i) => i,
        None => {
            liste.push(FicheImportee::new(FicheVisee::Nommee(fiche.clone()), &libelle(), EtatFiche::Existante, Vec::new(), Vec::new(), &FicheProposee::vide(fiche.nom())));
            liste.len() - 1
        }
    };
    &mut liste[rang]
}

/// La fiche Employeur existante de la reponse, ajoutee si elle ne la porte pas encore, sous sa raison sociale.
fn entreprise_existante<'a>(reponse: &'a mut Importation, ctx: &Contexte) -> &'a mut FicheImportee {
    reponse.entreprise.get_or_insert_with(|| {
        let libelle = match ctx.entreprise.raison_sociale.portee() {
            Some(r) => r,
            None => "L'employeur, sans raison sociale",
        };
        FicheImportee::new(FicheVisee::Nommee(FicheNommee::Entreprise), libelle, EtatFiche::Existante, Vec::new(), Vec::new(), &FicheProposee::vide(NomDeFiche::Entreprise))
    })
}

/// Le libelle d'une fiche salarie existante : son nom, puis son prenom en capitales initiales, ce que la fiche dit.
fn libelle_salarie(fiche: &droit::fiche::ChampsSalarie) -> String {
    [fiche.nom.en_texte(), fiche.prenom.portee().map(declarations::champs::titre)].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// Note dans l'entree d'un salarie ce que ses bulletins completent, chaque case avec le bulletin le plus recent qui
/// l'imprime (`identite`) ; l'adresse, le statut, l'anciennete et la cle du NIR, avec le plus recent.
fn noter_par_champ(entree: &mut FicheImportee, champs: &ChampsSalarie, ls: &[&Lu], chemin: &dyn Fn(&Lu) -> CheminRelatif) -> R<()> {
    let Some(dernier) = ls.last() else { return Ok(()) };
    let par: HashMap<CaseDeFiche, &Lu> = identite(ls).into_iter().map(|(cle, _, l)| (cle.into(), l)).collect();
    let table = droit::cases_des_fiches::fiche(NomDeFiche::Salarie)?;
    for k in champs.cases_dites() {
        let Some(v) = champs.valeur_ecrite(k) else { continue };
        // Une forme lisible vient du bulletin de sa forme declaree.
        let base = match completer::forme_declaree_de(&table, k) {
            Some(b) => b,
            None => k,
        };
        let l = match par.get(&base) {
            Some(l) => *l,
            None => *dernier,
        };
        entree.noter(&[(k, v)], &Origine::bulletin(Some(chemin(l)), Some(l.page)));
    }
    Ok(())
}

/// Ce que les bulletins d'un salarie impriment de lui, champ par champ : le plus recent qui l'imprime (`ls` dans
/// l'ordre du temps). (cle de la fiche, valeur, bulletin d'ou elle vient.)
fn identite<'a>(ls: &[&'a Lu]) -> Vec<(CaseSalarie, String, &'a Lu)> {
    let mut out: Vec<(CaseSalarie, String, &'a Lu)> = Vec::new();
    for l in ls {
        let s = &l.b.salarie;
        for (cle, v) in [
            (CaseSalarie::Nom, s.identite.nom.clone()),
            (CaseSalarie::Prenom, s.identite.prenoms.clone()),
            (CaseSalarie::DateNaissance, s.identite.naissance.map(|d| d.iso())),
            (CaseSalarie::NumCongesSpectacles, s.conges_spectacles.clone()),
            (CaseSalarie::Emploi, s.emploi.clone()),
            (CaseSalarie::CodeSalarie, s.code.clone()),
        ] {
            let Some(v) = v.map(|x| x.trim().to_string()).filter(|x| !x.is_empty()) else { continue };
            out.retain(|x| x.0 != cle);
            out.push((cle, v, l));
        }
    }
    out
}

/// Les champs d'identite que les bulletins disent autrement que la fiche (compares sans casse ni accents). L'emploi
/// change d'un contrat a l'autre, le code salarie d'un logiciel a l'autre : ils ne sont pas compares.
fn ecarts_salarie(fiche: &ChampsSalarie, ls: &[&Lu], chemin: &dyn Fn(&Lu) -> CheminRelatif) -> Vec<Ecart> {
    let mut out = Vec::new();
    for (cle, lu, l) in identite(ls) {
        if !matches!(cle, CaseSalarie::Nom | CaseSalarie::Prenom | CaseSalarie::DateNaissance | CaseSalarie::NumCongesSpectacles) {
            continue;
        }
        // Une case vide ou « A COMPLETER » n'est pas un ecart : l'import la complete.
        let Some(a) = fiche.valeur_ecrite(cle.into()).filter(|v| !crate::fiches::case_vide(Some(v))) else { continue };
        // Le numero Congés Spectacles est la partie `numero` de sa case ; « n'en a pas » n'en dit aucun, rien a comparer.
        let ecrit = match cle {
            CaseSalarie::NumCongesSpectacles => droit::fiche::FicheSaisie::ecrite_au_chemin(fiche, cle.into(), &["numero"]),
            _ => a.ecrite(),
        };
        let Some(mot) = ecrit.mot().map(str::to_string) else { continue };
        if compare(&mot) == compare(&lu) {
            continue;
        }
        out.push(Ecart::new(cle, a, DitPar::Bulletin { bulletin: lu, fichier: chemin(l), page: l.page }));
    }
    out
}

/// Ce que le bulletin dit de l'entreprise autrement que la fiche (compare sans casse ni accents) : le Siret, le NAF, et
/// la raison sociale, l'adresse, l'IDCC et le compte Urssaf -- ce que `fiche_entreprise` en lit (`lue`).
fn ecarts_entreprise(fiche: &ChampsEntreprise, lue: &ChampsEntreprise, l: &Lu, chemin: &CheminRelatif) -> Vec<Ecart> {
    let mut out = Vec::new();
    use droit::fiche::CaseEntreprise as E;
    let t = |k: E| fiche.ecrite(k.into()).mot().map(str::to_string);
    let siret_fiche = match (t(E::Siret), t(E::Siren), t(E::Nic)) {
        (Some(s), _, _) => Some(s),
        (None, Some(s), Some(n)) => Some(format!("{}{}", s, n)),
        _ => None,
    };
    let de = |k: E| lue.ecrite(k.into()).mot().map(str::to_string);
    for (cle, a, lu) in [
        (E::Siret, siret_fiche, siret_lu(&l.b).map(|s| s.to_string())),
        (E::Naf, t(E::Naf), de(E::Naf)),
        (E::RaisonSociale, t(E::RaisonSociale), de(E::RaisonSociale)),
        (E::Adresse, t(E::Adresse), de(E::Adresse)),
        (E::CodePostal, t(E::CodePostal), de(E::CodePostal)),
        (E::Commune, t(E::Commune), de(E::Commune)),
        (E::Idcc, t(E::Idcc), de(E::Idcc)),
        (E::UrssafCompte, t(E::UrssafCompte), de(E::UrssafCompte)),
    ] {
        let (Some(a), Some(lu)) = (a, lu) else { continue };
        let a = ValeurDeCase::texte(a);
        if crate::fiches::case_vide(Some(&a)) || a.ecrite().mot().is_some_and(|m| compare(m) == compare(&lu)) {
            continue;
        }
        out.push(Ecart::new(cle, a, DitPar::Bulletin { bulletin: lu, fichier: chemin.clone(), page: l.page }));
    }
    out
}

/// CE QUE LE BULLETIN IMPRIME EN MINUSCULES EST DEJA LA FORME LISIBLE : « La Fanfare des Toits », « 3 quai de
/// la Fosse » vont tels quels dans la case qu'on lit (`<cle>_affichage`), la forme declaree s'en derive a l'ecriture.
/// Un texte tout en capitales (CoolPaie imprime ainsi noms et adresses) n'en dit pas la casse : sa forme lisible se
/// fait comme ailleurs (`champs::combler_affichage`). Sans cela, « La Fanfare des Toits » devenait « La Fanfare Des
/// Toits ».
fn lisibles_de_la_piece<F: SorteDeFiche>(f: &mut F::Plate, fautes: &mut Vec<FauteDeCase>) -> R<()> {
    for c in droit::cases_des_fiches::fiche(F::NOM)? {
        let Some(source) = c.derive_de else { continue };
        if f.dite(source) {
            continue;
        }
        let MotEcrit::Mot(v) = f.ecrite(c.cle) else { continue };
        if v.chars().any(char::is_lowercase) {
            match FauteDeCase::pose::<F::Changement>(source, &v) {
                Ok(ch) => F::appliquer(f, ch),
                Err(faute) => fautes.push(faute),
            }
        }
    }
    Ok(())
}

/// Le texte qu'ecrit la case `k` de `f`, s'il en ecrit un.
fn texte_de<P: FicheSaisie>(f: &P, k: CaseDeFiche) -> Option<String> {
    match f.ecrite(k) {
        MotEcrit::Mot(t) => Some(t),
        MotEcrit::Vide | MotEcrit::Nombre(_) | MotEcrit::OuiNon(_) | MotEcrit::Structure | MotEcrit::StructureVide => None,
    }
}

/// LA FORME LISIBLE QUE LA PIECE IMPRIME, DANS UNE FICHE QUE L'IMPORT CREE D'UNE DSN : la DSN ecrit sans accent ni
/// minuscule (« CHAMPMESLE », norme DSN, caracteres autorises), la forme lisible qu'on en tire n'est qu'une
/// reconstitution (« Champmesle »). Quand le bulletin imprime le meme texte (compare sans casse ni accents) avec ce que
/// la DSN a perdu (« CHAMPMESLÉ », « Séraphine »), sa forme lisible (`lisibles_de_la_piece`, `champs::combler_affichage`)
/// remplace la reconstitution ; la forme declaree s'en derive a l'ecriture, au seul endroit qui la derive. Une forme
/// lisible que la fiche ne tient pas de la forme declaree (le metier du catalogue) reste la sienne.
fn lisibles_de_la_piece_sur<F: SorteDeFiche>(fiche: &F::Plate, proposees: &F::Plate) -> R<F::Plate> {
    let mut out = F::Plate::default();
    for c in droit::cases_des_fiches::fiche(F::NOM)? {
        let Some(source) = c.derive_de else { continue };
        let (Some(officiel), Some(lisible)) = (texte_de(fiche, c.cle), texte_de(fiche, source)) else { continue };
        let (Some(officiel_piece), Some(lisible_piece)) = (texte_de(proposees, c.cle), texte_de(proposees, source)) else { continue };
        if lisible_piece == lisible || compare(&officiel_piece) != compare(&officiel) {
            continue;
        }
        let mut seul = F::Plate::default();
        seul.prendre(fiche, c.cle);
        let reconstitue = crate::fiches::comblee::<F>(&seul)?;
        if texte_de(&reconstitue, source) == Some(lisible) {
            out.prendre(proposees, source);
        }
    }
    Ok(out)
}

/// La fiche d'un salarie qu'aucune fiche ni aucune DSN ne porte : ce que ses bulletins impriment, champ par champ le
/// plus recent (`ls` dans l'ordre du temps) ; et la faute de chaque case qu'ils impriment hors de son type.
fn fiche_salarie(nir: &Nir, ls: &[&Lu], idcc: Option<&droit::fiche::Idcc>) -> R<(ChampsSalarie, Vec<FauteDeCase>)> {
    let mut s = SalarieLu::de(nir);
    let mut fautes = Vec::new();
    for (cle, v, _) in identite(ls) {
        if let Some(case) = s.case(cle) {
            *case = Some(v);
        }
    }
    s.date_naissance = ls.iter().rev().find_map(|l| l.b.salarie.identite.naissance.and_then(|n| n.jour()));
    if let Some((rue, cp, commune)) = ls.iter().rev().find_map(|l| adresse_lue(&l.b.salarie.adresse)) {
        s.adresse = Some(rue).filter(|r| !r.is_empty());
        s.code_postal = de_la_piece(Some(CodePostal::d_une_piece(&cp)), CaseSalarie::CodePostal, &mut fautes);
        s.commune = Some(commune);
    }
    s.nir_cle = ls.iter().rev().find_map(|l| l.cle_nir.clone()).or_else(|| droit::fiche::CleNir::du_nir(nir));
    s.date_anciennete = ls.iter().map(|l| l.b.periode.debut()).min();
    let statut = ls.iter().rev().find_map(|l| l.b.salarie.statut.as_deref());
    // Une salariee recoit le metier au feminin, comme dans sa fiche (`routes::mois::emploi`) : le sexe que porte son NIR.
    let femme = nir.sexe() == Some(droit::fiche::Sexe::Feminin);
    let metier = statut_et_metier(statut, s.emploi.as_deref(), femme, idcc)?;
    let (fiche, f_fautes) = salarie_propose(s, &metier)?;
    fautes.extend(f_fautes);
    Ok((fiche, fautes))
}

/// CE QU'UNE PIECE IMPRIME D'UN SALARIE, sous les cases de sa fiche.
#[derive(Serialize)]
struct SalarieLu {
    nir: Nir,
    #[serde(skip_serializing_if = "Option::is_none")]
    nir_cle: Option<droit::fiche::CleNir>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prenom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nom_usage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pseudonyme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date_naissance: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_conges_spectacles: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    emploi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_salarie: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adresse: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_postal: Option<CodePostal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commune: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date_anciennete: Option<Jour>,
}

impl SalarieLu {
    /// Un salarie a son NIR, dont aucune case n'est encore lue.
    fn de(nir: &Nir) -> SalarieLu {
        SalarieLu {
            nir: nir.clone(),
            nir_cle: None,
            nom: None,
            prenom: None,
            nom_usage: None,
            pseudonyme: None,
            date_naissance: None,
            num_conges_spectacles: None,
            emploi: None,
            code_salarie: None,
            adresse: None,
            code_postal: None,
            commune: None,
            date_anciennete: None,
        }
    }

    /// La case de texte d'identite `cle` (`identite`) ; la date de naissance, un jour, se pose a part.
    fn case(&mut self, cle: CaseSalarie) -> Option<&mut Option<String>> {
        match cle {
            CaseSalarie::Nom => Some(&mut self.nom),
            CaseSalarie::Prenom => Some(&mut self.prenom),
            CaseSalarie::DateNaissance => None,
            CaseSalarie::NumCongesSpectacles => Some(&mut self.num_conges_spectacles),
            CaseSalarie::Emploi => Some(&mut self.emploi),
            CaseSalarie::CodeSalarie => Some(&mut self.code_salarie),
            autre => unreachable!("`identite` ne nomme pas la case {}", NomDeCase::from(autre)),
        }
    }
}

/// La fiche d'un salarie que proposent ses pieces : ce qu'elles impriment de lui, puis ce que son statut et son metier
/// donnent (`statut_et_metier` : l'emploi du catalogue remplace l'intitule imprime), ses formes lisibles ; et la faute
/// de chaque case qu'elles impriment hors de son type (la case reste vide). Active ou archivee, la fiche a creer l'est
/// une fois toutes ses pieces lues (`ranger_les_salaries`).
fn salarie_propose(s: SalarieLu, metier: &EmploiEngagement) -> R<(ChampsSalarie, Vec<FauteDeCase>)> {
    let (mut f, mut fautes): (ChampsSalarie, Vec<FauteDeCase>) = proposee::de(&s)?;
    let (m, fautes_du_metier): (ChampsSalarie, Vec<FauteDeCase>) = proposee::de(metier)?;
    f.fondre(&m);
    fautes.extend(fautes_du_metier);
    lisibles_de_la_piece::<FicheSalarieDatee>(&mut f, &mut fautes)?;
    Ok((crate::fiches::comblee::<FicheSalarieDatee>(&f)?, fautes))
}

/// Ce que dit une page d'un salarie reste de cote (`ecarter_les_sans_nom`).
const SALARIE_SANS_NOM: &str = "son salarié reste de côté : aucune de ses pièces ne dit son nom";

/// UN SALARIE QUE SES PIECES NE NOMMENT PAS RESTE DE COTE, lui seul, une fois toutes ses pieces lues (une autre piece a
/// pu dire son nom) : sa fiche ne se cree pas (`fiches::se_nomme`, le refus que son ecriture rendrait), et sans elle, rien
/// de ses pieces ne se rattache ; le reste de l'import se fait. Rend leurs NIR, pour que l'apercu ne compte rien d'eux.
fn ecarter_les_sans_nom(a_creer: &mut Vec<ACreer>, reponse: &mut Importation) -> HashSet<Nir> {
    let mut ecartes = HashSet::new();
    a_creer.retain(|a| {
        let (Some(s), Some(entree)) = (a.donnees.salarie(), a.rang.and_then(|i| reponse.salaries.get_mut(i))) else { return true };
        if crate::fiches::se_nomme::<FicheSalarieDatee>(s).is_ok() {
            return true;
        }
        entree.mettre_de_cote(FicheNonEcrite::SansNom);
        ecartes.extend(a.nir().cloned());
        false
    });
    ecartes
}

/// ACTIVE OU ARCHIVEE : chaque fiche de salarie que l'import cree, une fois toutes ses pieces lues
/// (`import::derniere_piece`). Celle qu'aucune piece ne date garde sa case vide. La reponse montre la fiche rangee, et ses
/// anomalies se refont (une fiche archivee ne crie pas : `champs::verifier_fiche`).
fn ranger_les_salaries(a_creer: &mut [ACreer], reponse: &mut Importation, derniere_piece: &HashMap<Option<Nir>, DernierePiece>, aujourdhui: Jour) -> R<()> {
    for a in a_creer.iter_mut().filter(|a| a.donnees.nom() == NomDeFiche::Salarie) {
        let nir = a.nir().cloned();
        let Some(s) = FicheSalarieDatee::de_la_proposee(&mut a.donnees) else { continue };
        s.actif = match derniere_piece.get(&nir) {
            Some(d) => d.active(aujourdhui)?,
            None => None,
        };
        if let Some(e) = a.rang.and_then(|i| reponse.salaries.get_mut(i)) {
            e.poser(&a.donnees, verifier_comme_a_l_ecriture(&a.donnees, &a.fautes)?);
        }
    }
    Ok(())
}

/// Ce que le statut et l'emploi qu'un bulletin imprime disent du salarie, en champs de sa fiche.
///
/// LE STATUT, EN TOUTES LETTRES, et rien de plus : « Artiste » ou « Technicien » font la case « Artiste ou
/// technicien » ; « Cadre » ou « Non cadre », la case « Cadre ou non cadre » (S21.G00.40.003 : 01 cadre, 04 non cadre,
/// cahier technique 2026.1 p. 183) ; « artiste cadre » dit les deux. « Non cadre » ne dit pas artiste ou technicien :
/// cette case-la reste a remplir, et l'apercu le dit.
///
/// L'EMPLOI, QUAND IL NOMME UN METIER DU CATALOGUE ET UN SEUL : « MUSICIEN » est le metier MUS010 ; la fiche
/// prend alors ce que le choix de ce metier donne (`emplois::resoudre` : le code PCS-ESE, le code France Travail, le
/// statut conventionnel), comme si on l'avait choisi dans la liste. Le statut et la qualite de cadre imprimes priment
/// sur ceux du catalogue. Un intitule qui ne nomme aucun metier, ou plusieurs, reste tel quel : le metier se choisit
/// dans la fiche apres l'import, et l'apercu le dit.
///
/// LE METIER SE RESOUT SOUS LA CONVENTION COLLECTIVE QUE LES PIECES DECLARENT (`idcc`) : un metier peut etre cadre dans
/// l'une et pas dans l'autre (`emplois::Metier::cadre_par_defaut`). Aucune : celle du catalogue par defaut.
pub(crate) fn statut_et_metier(statut: Option<&str>, emploi: Option<&str>, femme: bool, idcc: Option<&droit::fiche::Idcc>) -> R<EmploiEngagement> {
    let mots: Vec<String> = statut.into_iter().flat_map(bulletin_lu::jetons).collect();
    let dit = mots.iter().find_map(|m| match m.as_str() {
        "artiste" => Some(droit::fiche::Statut::Artiste),
        "technicien" => Some(droit::fiche::Statut::Technicien),
        _ => None,
    });
    let rc = mots.iter().position(|m| m == "cadre" || m == "noncadre").map(|i| {
        let non = mots[i] == "noncadre" || (i > 0 && mots[i - 1] == "non");
        if non { droit::fiche::StatutCategorielRc::NonCadre } else { droit::fiche::StatutCategorielRc::Cadre }
    });
    metier_dit(dit, rc, emploi, femme, idcc)
}

/// Ce que le statut et la qualite de cadre qu'une piece dit (lus a sa porte) et l'emploi qu'elle imprime disent du
/// salarie, en champs de sa fiche (`statut_et_metier`).
fn metier_dit(
    statut: Option<droit::fiche::Statut>,
    rc: Option<droit::fiche::StatutCategorielRc>,
    emploi: Option<&str>,
    femme: bool,
    idcc: Option<&droit::fiche::Idcc>,
) -> R<EmploiEngagement> {
    let mut f = EmploiEngagement::default();
    let e = &mut f.ecrit;
    e.emploi = emploi.map(str::trim).filter(|i| !i.is_empty()).map(str::to_string);
    e.statut = statut;
    e.statut_categoriel_rc = rc;
    let Some(intitule) = e.emploi.clone() else { return Ok(f) };
    if let Some((metier, feminin)) = droit::emplois::par_intitule(&intitule).map_err(|m| m.reclasser(Classe::Refuse))? {
        let cadre = e.statut_categoriel_rc.map(|s| s == droit::fiche::StatutCategorielRc::Cadre);
        let r = droit::emplois::resoudre(&metier, cadre, feminin || femme, idcc, None).map_err(|m| m.reclasser(Classe::Refuse))?;
        // Ce que le choix du metier donne ; le statut imprime prime.
        e.emploi = Some(r.emploi);
        e.pcs_ese = r.pcs_ese.or(e.pcs_ese.take());
        e.code_emploi_ft = r.code_emploi_ft.or(e.code_emploi_ft.take());
        e.statut.get_or_insert(r.statut);
        e.statut_conventionnel = r.statut_conventionnel.or(e.statut_conventionnel);
        e.statut_categoriel_rc = Some(r.statut_categoriel_rc);
        f.emploi_affichage = Some(r.emploi_affichage);
    }
    Ok(f)
}

/// Le statut et l'emploi imprimes disent-ils quelque chose ?
fn dit_quelque_chose(e: &EmploiEngagement) -> bool {
    *e != EmploiEngagement::default()
}

/// La suite des licences que les bulletins impriment (mois, numero), la plus ancienne d'abord, comme les DSN.
fn licences_lues(lus: &[Lu]) -> Vec<(Mois, String)> {
    let mut licences: Vec<(Mois, String)> = Vec::new();
    for x in lus {
        if let Some(n) = x.b.entreprise.licence.as_deref().filter(|n| !n.is_empty()) {
            if licences.last().is_none_or(|p| p.1 != n) {
                licences.push((x.mois, n.to_string()));
            }
        }
    }
    licences
}

/// La fiche de l'employeur, des bulletins : le plus recent pour l'identite, la premiere licence (`poser_licence`).
fn fiche_entreprise(lus: &[Lu], l: &Lu) -> R<(ChampsEntreprise, Vec<FauteDeCase>)> {
    use droit::fiche::CaseEntreprise as E;
    let e = &l.b.entreprise;
    let mut fautes = Vec::new();
    let siret = de_la_piece(siret_imprime(&l.b), E::Siret, &mut fautes);
    let adresse = adresse_lue(&e.adresse);
    let f = EntrepriseLue {
        raison_sociale: e.employeur.raison_sociale.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(str::to_string),
        siren: siret.as_ref().map(droit::fiche::Siret::siren),
        nic: siret.as_ref().map(droit::fiche::Siret::nic),
        siret: siret.clone(),
        naf: de_la_piece(e.naf.as_deref().map(CodeNaf::d_une_piece), E::Naf, &mut fautes),
        adresse: adresse.as_ref().map(|a| a.0.clone()).filter(|r| !r.is_empty()),
        code_postal: de_la_piece(adresse.as_ref().map(|a| CodePostal::d_une_piece(&a.1)), E::CodePostal, &mut fautes),
        commune: adresse.as_ref().map(|a| a.2.clone()),
        idcc: idcc_du_bulletin(&l.b)?,
        urssaf_compte: urssaf_lu(&l.b),
        licence_spectacle: licences_lues(lus).first().map(|x| x.1.clone()),
        ..EntrepriseLue::default()
    };
    let (fiche, f_fautes) = entreprise_proposee(f)?;
    fautes.extend(f_fautes);
    Ok((fiche, fautes))
}

/// LA CONVENTION COLLECTIVE QU'UN BULLETIN IMPRIME (`droit::clauses::idcc_imprime`) ; rien s'il ne la dit pas.
pub(crate) fn idcc_du_bulletin(b: &BulletinLu) -> R<Option<droit::fiche::Idcc>> {
    let Some(c) = b.entreprise.convention.as_deref() else { return Ok(None) };
    droit::clauses::idcc_imprime(c).map_err(|m| m.reclasser(Classe::Refuse))
}

/// CE QU'UNE PIECE IMPRIME DE L'ENTREPRISE, sous les cases de sa fiche.
#[derive(Serialize, Default)]
struct EntrepriseLue {
    #[serde(skip_serializing_if = "Option::is_none")]
    raison_sociale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    siren: Option<droit::fiche::Siren>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nic: Option<droit::fiche::Nic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    siret: Option<droit::fiche::Siret>,
    #[serde(skip_serializing_if = "Option::is_none")]
    naf: Option<CodeNaf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adresse: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_postal: Option<CodePostal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commune: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    idcc: Option<droit::fiche::Idcc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    urssaf_compte: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    licence_spectacle: Option<String>,
    #[serde(rename = "congesspectacles_adherent", skip_serializing_if = "Option::is_none")]
    adherent: Option<String>,
}

/// La fiche de l'employeur que proposent ses pieces : ce qu'elles impriment, ses formes lisibles (celles que la piece
/// imprime en minuscules, `lisibles_de_la_piece`), et son nom en clair (`routes::import::entreprise_comblee`) ; et la
/// faute de chaque case qu'elles impriment hors de son type (la case reste vide).
fn entreprise_proposee(e: EntrepriseLue) -> R<(ChampsEntreprise, Vec<FauteDeCase>)> {
    let (mut f, mut fautes): (ChampsEntreprise, Vec<FauteDeCase>) = proposee::de(&e)?;
    lisibles_de_la_piece::<FicheEntrepriseDatee>(&mut f, &mut fautes)?;
    Ok((ri::entreprise_comblee(&f)?, fautes))
}

/// Les lignes de cotisation que le bulletin `b` imprime, dans la forme d'une paie importee.
pub(crate) fn cotisations_imprimees(b: &BulletinLu) -> Vec<engagement::importe::CotisationImprimee> {
    use engagement::calcul::BaseDeCotisation;
    use engagement::ecarts::RegroupementDeComparaison;
    use engagement::importe::CotisationImprimee;
    b.cotisations
        .iter()
        .map(|c| {
            let cotisation = c.cotisation.clone();
            let id = match &cotisation {
                Some(RegroupementDeComparaison::Cotisation(id)) => Some(id),
                Some(_) | None => None,
            };
            CotisationImprimee {
                famille: c.famille.clone(),
                libelle: c.libelle.clone(),
                base: c.base.map(|n| BaseDeCotisation::imprimee(id, n)),
                cotisation,
                taux_employeur: c.taux_employeur,
                montant_employeur: c.montant_employeur,
                taux_salarie: c.taux_salarie,
                montant_salarie: c.montant_salarie,
                hors_total: c.hors_total,
            }
        })
        .collect()
}

/// Complete une paie par le bulletin. Sur le brut, le net imposable, le net a payer et le PAS, le bulletin l'emporte ;
/// ailleurs il remplit ce qui est vide et note ce qui differe. Rend les ecarts : (champ, valeur d'avant, le bulletin
/// l'emporte, valeur du bulletin).
///
/// SES LIGNES (`lignes`, `lignes_imprimees`) ; une ligne de cotisation prend sa base dans la grandeur que sa cotisation
/// compte (`BaseDeCotisation::imprimee`).
fn completer(ligne: &mut PaieVersee, b: &BulletinLu, lignes: Vec<engagement::importe::LigneImprimee>, copie: &NomDeFichier, page: usize, idcc: Option<&droit::fiche::Idcc>) -> R<Vec<(ChampDEcart, String, bool, String)>> {
    use engagement::importe::BulletinSource;
    let mut ecarts = Vec::new();
    let pas = b.pas.as_ref().and_then(|p| p.montant);
    for (champ, place, v) in [
        (ChampDEcart::Brut, &mut ligne.brut, Some(b.brut)),
        (ChampDEcart::NetImposable, &mut ligne.nets.net_imposable, b.net_imposable),
        (ChampDEcart::NetAPayer, &mut ligne.net_a_payer, b.net_a_payer),
        (ChampDEcart::Pas, &mut ligne.nets.pas, pas),
    ] {
        let Some(v) = v else { continue };
        if let Some(avant) = place.filter(|a| *a != v) {
            ecarts.push((champ, socle::texte::euros(avant), true, socle::texte::euros(v)));
        }
        *place = Some(v);
    }
    let plein = |x: &Option<String>| x.clone().filter(|s| !s.trim().is_empty());
    match (&ligne.numero_objet, objet_imprime(b)) {
        (None, o) => ligne.numero_objet = o,
        (Some(avant), Some(o)) if !avant.meme(&o) => ecarts.push((ChampDEcart::NumeroObjet, avant.to_string(), false, o.to_string())),
        _ => {}
    }
    // Le taux du prelevement que le bulletin imprime, quand la DSN ne l'a pas declare.
    if ligne.nets.taux_pas.is_none() {
        ligne.nets.taux_pas = b.pas.as_ref().and_then(|p| p.taux);
    }
    if ligne.verse_le.is_none() {
        ligne.verse_le = b.regle_le;
    }
    for (place, x) in [(&mut ligne.spectacle, &b.spectacle), (&mut ligne.analytique, &b.analytique)] {
        if let Some(x) = plein(x) {
            *place = Some(x);
        }
    }
    for (place, x) in [
        (&mut ligne.cotisations_salariales, b.total_salarie),
        (&mut ligne.cotisations_patronales, b.total_employeur),
        (&mut ligne.cout_employeur, b.cout_employeur),
        (&mut ligne.net_social, b.net_social),
        (&mut ligne.net_avant_impot, b.net_avant_impot),
    ] {
        if x.is_some() {
            *place = x;
        }
    }
    ligne.lignes = lignes;
    ligne.dates = b.dates_travaillees.clone();
    ligne.duree_du_travail = b.duree_du_travail;
    ligne.abattement = b.abattement;
    ligne.cotisations = Some(cotisations_imprimees(b));
    // Le statut et l'emploi que CE bulletin imprime : un salarie artiste un mois peut etre technicien, ou non cadre au
    // regime general, un autre ; la comparaison des calculs lit celui de la paie (`engagement::ecarts`), pas la fiche.
    let imprime = statut_et_metier(b.salarie.statut.as_deref(), b.salarie.emploi.as_deref(), false, idcc)?;
    if dit_quelque_chose(&imprime) {
        ligne.emploi_imprime = Some(imprime);
    }
    ligne.bulletin = Some(BulletinSource { fichier: copie.clone(), page: page as u64, logiciel: b.logiciel.clone(), numero: b.numero.clone(), contrat: b.contrat.as_deref().and_then(NumeroContrat::d_une_piece) });
    Ok(ecarts)
}

/// CE QUE LA PAIE ET LE BULLETIN DISENT AUTREMENT DE L'ACTIVITE DU MOIS ET DES DATES DU CONTRAT (Léandre, 01/12/2026 :
/// dit dans le compte rendu de l'import, et la ; ticket 507). Ne se compare que ce que les deux disent : la paie (la DSN
/// deposee, ou l'historique) ses cachets, ses heures et ses jours (`PaieVersee::heures`), le bulletin ce que ses lignes
/// et ses cumuls comptent (`c`, `bulletin_lu::compteurs`). Les heures, exactes, sauf face a une paie deja arrondie a
/// l'heure (`contrat_du_bulletin` les compte ainsi) : en heures entieres alors. La DSN vaut (atelier/docs/IMPORT.md, « L'import ») : l'ecart est note, sauf quand le
/// bulletin du mois d'un permanent remplace l'activite de sa paie (`remplace`) : il l'emporte alors. Les dates : la periode
/// que le bulletin paie tient dans le contrat que la paie dit, ou non (`ecrite::tient_dans`, la regle du meme contrat) ;
/// rien n'y est applique. Celles d'un permanent ne se comparent pas (`ecrite::permanent`, le critere du meme contrat) :
/// le bulletin de son mois d'entree paie le mois entier.
fn ecarts_d_activite(p: &PaieVersee, b: &BulletinLu, c: Option<&Compteurs>, remplace: bool) -> R<Vec<(ChampDEcart, String, bool, String)>> {
    use socle::grandeurs::ecrit::sans_zero::dit;
    let mut ecarts = Vec::new();
    if let Some(c) = c {
        if let (Some(a), Some(n)) = (p.cachets, c.cachets) {
            if a != n {
                ecarts.push((ChampDEcart::Cachets, dit(a), remplace, dit(n)));
            }
        }
        if let (Some(a), Some(n)) = (p.heures, c.heures) {
            if engagement::importe::heures_differentes(a, n) {
                ecarts.push((ChampDEcart::Heures, dit(a), remplace, dit(n)));
            }
        }
        if let (Some(a), Some(n)) = (p.jours, c.jours) {
            if a != n {
                ecarts.push((ChampDEcart::Jours, dit(a), remplace, dit(n)));
            }
        }
    }
    if !crate::importation::ecrite::permanent(p.nature)? {
        if let Some(d) = p.periode.filter(|d| !crate::importation::ecrite::tient_dans(b.periode.into(), *d)) {
            let ecrite = match d.fermee() {
                Some(f) => f.to_string(),
                None => format!("depuis le {}", d.debut().dit()),
            };
            ecarts.push((ChampDEcart::Dates, ecrite, false, b.periode.to_string()));
        }
    }
    Ok(ecarts)
}

/// LES LIGNES DE REMUNERATION QU'UN BULLETIN IMPRIME, rattachees : chacune prend ce qu'elle paie dans l'unite de sa
/// rubrique, que le catalogue de la compagnie (`catalogues`, dont le refus ne ferme que la ligne qui le lit) dit a la fin
/// de la periode du bulletin (`PaiementDeLigne::imprime`). `Ok(Err(raison))` : une ligne ne se lit pas dans son unite
/// (des cachets a virgule) ; la page se met de cote et le dit (regle 1).
fn lignes_imprimees(b: &BulletinLu, catalogues: R<&Catalogues>) -> R<Result<Vec<engagement::importe::LigneImprimee>, String>> {
    use engagement::importe::LigneImprimee;
    use engagement::ligne::PaiementDeLigne;
    let mut out = Vec::new();
    for l in &b.lignes {
        let paiement = match (&l.rubrique, l.quantite, l.taux) {
            (Some(code), Some(q), Some(t)) => match PaiementDeLigne::imprime(catalogues.clone()?.rubrique(code, &b.periode.fin())?.unite, q, t) {
                Ok(p) => Some(p),
                Err(e) => return Ok(Err(format!("la ligne « {} » ne se lit pas : {}", l.libelle, e))),
            },
            // Une ligne a l'heure qui n'imprime que ses heures (« (3 h) ») : ses heures sont sa quantite.
            (Some(code), None, Some(t)) => match (catalogues.clone()?.rubrique(code, &b.periode.fin())?.unite, l.heures_imprimees) {
                (droit::catalogue::Unite::Heure, Some(h)) => Some(PaiementDeLigne::Heures(h, t.grandeur())),
                _ => None,
            },
            _ => None,
        };
        out.push(LigneImprimee { libelle: l.libelle.clone(), montant: l.montant, soumis: l.soumis, rubrique: l.rubrique.clone(), paiement, heures: l.heures, heures_imprimees: l.heures_imprimees });
    }
    Ok(Ok(out))
}

/// Le contrat qu'un bulletin atteste, tel qu'un engagement importe le porte (`importe.contrat`), et ce qu'il compte : `b`,
/// lu a la page `page` du fichier dont `copie` est la copie. L'import d'une compagnie le prend, et les droits d'un
/// intermittent depuis ses pieces (`accueil::droits_des_pieces`).
/// Les heures se comptent en heures entieres comme celles d'une saisie (`cumul::engagement_de_paie` : arrondi au
/// pair) ; des jours qui ne sont pas entiers, ou un compteur inconnu, ne font pas de contrat (des cachets sont entiers :
/// `Cachets`).
pub(crate) fn contrat_du_bulletin(b: &BulletinLu, page: usize, c: &Compteurs, salarie: &Option<IdSalarie>, copie: &NomDeFichier) -> R<(Compte, ContratLu)> {
    // LES JOURS TRAVAILLES sont ceux qu'atteste l'attestation employeur mensuelle de l'intermittent (annexes 8 et 10) ;
    // un permanent paye au mois n'en a pas, et son bulletin n'imprime ni dates travaillees ni cumul de jours : son
    // contrat ne compte pas de jours (0), il ne les « ignore » pas.
    let jours = if c.jours.is_none() && !marque_d_intermittent(b) { Some(Jours::ZERO) } else { c.jours };
    let (Some(cachets), Some(heures), Some(jours)) = (c.cachets, c.heures, jours) else {
        let manque: Vec<&str> =
            [("cachets", c.cachets.is_none()), ("heures", c.heures.is_none()), ("jours", c.jours.is_none())].iter().filter(|x| x.1).map(|x| x.0).collect();
        return Err(socle::refus!("{} inconnu(s), on ne les devine pas", manque.join(", ")));
    };
    fn entier<G: socle::grandeurs::Grandeur>(x: G, quoi: &str) -> R<G> {
        socle::grandeurs::entiere(x).ok_or_else(|| socle::refus!("{} non entiers ({})", quoi, socle::grandeurs::ecrit::sans_zero::dit(x)))
    }
    let (cachets, jours) = (socle::grandeurs::sans_zero(cachets), entier(jours, "jours")?);
    let heures = heures.entieres();
    let brut = b.brut.au_centime();
    let compte = Compte { heures, cachets, jours, brut };
    let ligne = contrat_atteste(b, page, (Some(heures), Some(cachets), Some(jours), Some(brut)), c.heures_enseignement, salarie, copie);
    Ok((compte, ligne))
}

/// LE CONTRAT D'UNE PAGE LUE SUR UNE IMAGE (`import::bulletin_lu::ce_qu_une_image_dit`), chacune de ses valeurs sure ou a
/// verifier ; une valeur absente reste vide (elle ne se devine pas : la personne la saisit). Les jours, que la page ne
/// montre pas et que la personne ne corrige pas, ne se prennent que surs : un nombre douteux n'est pas lu et ne compte
/// pas. Son employeur, sa nature et ses numeros, comme d'un bulletin a texte (`contrat_atteste`). Un nombre de cachets
/// ou de jours non entier est une lecture fausse : il reste vide.
pub(crate) fn contrat_d_une_image(b: &BulletinLu, page: usize, v: &bulletin_lu::ValeursDUneImage, copie: &NomDeFichier) -> ContratLu {
    let cachets = v.cachets.valeur().and_then(socle::grandeurs::entiere).map(socle::grandeurs::sans_zero);
    let jours = v.jours.sure().and_then(socle::grandeurs::entiere);
    let heures = v.heures.valeur().map(Heures::entieres);
    let brut = v.brut.valeur().map(Montant::au_centime);
    contrat_atteste(b, page, (heures, cachets, jours, brut), v.heures_enseignement, &None, copie)
}

/// LE CONTRAT QU'ATTESTE UN BULLETIN, ses compteurs tels qu'ils se lisent (`compte` : heures, cachets, jours, brut ; un
/// compteur qui ne se lit pas reste vide), l'enseignement dans les heures : sa nature, son numero d'objet, ses numeros.
fn contrat_atteste(
    b: &BulletinLu,
    page: usize,
    (heures, cachets, jours, brut): (Option<Heures>, Option<Cachets>, Option<Jours>, Option<Montant>),
    enseignement: Option<Heures>,
    salarie: &Option<IdSalarie>,
    copie: &NomDeFichier,
) -> ContratLu {
    let enseignement = enseignement.map(Heures::entieres);
    let plein = |x: &Option<String>| x.clone().filter(|s| !s.trim().is_empty());
    // LA NATURE DU CONTRAT : aucun des bulletins lus ne l'imprime en mention (`bulletins-lecture-base.json`), et rien sur la
    // page ne la fixe a coup sur. Deux marques disent un engagement du spectacle : la cotisation Congés Spectacles
    // (due pour l'artiste ou le technicien qui n'est pas employe douze mois de suite, D. 7121-41 du code du travail,
    // `atelier/reference/sources/caisse-conges-affiliation/LISEZ-MOI.md`) et le numero d'objet (interdit hors des
    // natures 02 et 10, CCH-11 : regle 6). Avec l'une d'elles, le bulletin atteste un CDDU.
    // Sans aucune, c'est le contrat d'un permanent -- CDI ou CDD de droit commun, que le bulletin ne dit pas et qu'on ne
    // devine pas : sa nature reste a dire, se demande apres l'import (`import::nature`), et le contrat ne se compare ni ne
    // se reprend en attendant (`Importe::nature_rangee` refuse de ranger ce qui a ete verse tant qu'elle reste a dire).
    let nature = marque_d_intermittent(b).then_some(NatureDeContrat::CdduSpectacle);
    let mut a = ContratAtteste::vide(Attestation::Bulletin, nature);
    a.numero_objet = objet_imprime(b);
    (a.heures, a.cachets, a.jours, a.brut) = (heures, cachets, jours, brut);
    a.heures_enseignement = enseignement.filter(|h| *h > Heures::ZERO);
    a.numero_bulletin = plein(&b.numero);
    // Le numero du contrat, quand le bulletin l'imprime : il se lit, il ne se tire pas (regle 4).
    a.numero_contrat = b.contrat.as_deref().and_then(engagement::numeros::NumeroContrat::d_une_piece);
    (a.fichier, a.page) = (Some(copie.clone()), Some(page as u64));
    ContratLu { salarie: salarie.clone(), periode: Some(b.periode.into()), numero: None, contrat: a }
}

/// Le bulletin porte-t-il une marque d'engagement du spectacle : un numero d'objet, ou une cotisation Congés
/// Spectacles (sous sa famille, ou une ligne qui la nomme : CoolPaie la range sous les autres contributions) ?
fn marque_d_intermittent(b: &BulletinLu) -> bool {
    objet_imprime(b).is_some()
        || b.cotisations.iter().any(|c| {
            (c.famille.as_ref() == Some(&droit::forme_bareme::FAMILLE_CONGES_SPECTACLES) || compare(&c.libelle).contains("congesspectacles"))
                && c.montant_employeur.is_some_and(|m| !m.est_nul())
        })
}

/// LE CODE ANALYTIQUE QU'UN BULLETIN IMPRIME, propose a la fiche du spectacle : lu dans le type de sa case comme ce que
/// le moteur y pose (`FauteDeCase::pose`) ; hors de sa forme, la case reste vide et sa faute se dit.
fn code_propose(texte: Option<&str>) -> (ChampsSpectacle, Vec<FauteDeCase>) {
    let mut code = ChampsSpectacle::default();
    let Some(t) = texte else { return (code, Vec::new()) };
    match FauteDeCase::pose::<droit::fiche::ChangementSpectacle>(CaseSpectacle::CodeAnalytique.into(), t) {
        Ok(ch) => {
            <FicheSpectacleDatee as droit::fiche::FicheDatee>::appliquer(&mut code, ch);
            (code, Vec::new())
        }
        Err(f) => (code, vec![f]),
    }
}

/// LE NUMERO D'OBJET QU'UN BULLETIN IMPRIME, la seule lecture de sa case (`NumeroObjetSpectacle::d_une_piece`) : a blanc,
/// aucun ; hors de sa forme, sa faute.
fn objet_du_bulletin(b: &BulletinLu) -> R<Option<NumeroObjetSpectacle>> {
    match b.numero_objet.as_deref() {
        Some(t) => NumeroObjetSpectacle::d_une_piece(t),
        None => Ok(None),
    }
}

/// Le numero d'objet du bulletin (`objet_du_bulletin`). Un numero hors de sa forme ne range le bulletin sous aucun
/// spectacle : aucune fiche ne recoit sa case, et le spectacle a creer ne nait que d'un numero lu ; sa faute est une
/// anomalie de la page (`faute_de_l_objet`).
fn objet_imprime(b: &BulletinLu) -> Option<NumeroObjetSpectacle> {
    match objet_du_bulletin(b) {
        Ok(n) => n,
        Err(_) => None,
    }
}

/// La faute du numero d'objet hors de sa forme qu'un bulletin imprime (`objet_du_bulletin`) : l'anomalie de sa page (#439).
fn faute_de_l_objet(b: &BulletinLu) -> Option<String> {
    match objet_du_bulletin(b) {
        Ok(_) => None,
        Err(e) => Some(format!("{} ; le bulletin ne se range sous aucun spectacle", e.phrase)),
    }
}

/// Le rang de la fiche de spectacle de la reponse qui porte ce numero d'objet (sans regarder la casse) ; `a_creer` : parmi
/// celles a creer seulement.
fn spectacle_du_numero(spectacles: &[FicheImportee], numero: &NumeroObjetSpectacle, a_creer: bool) -> Option<usize> {
    spectacles.iter().position(|e| (!a_creer || e.etat == EtatFiche::ACreer) && e.numero_objet().is_some_and(|n| n.meme(numero)))
}

// --------------------------------------------------------------------------------------------- les certificats et les AEM en PDF

/// LA NATURE QU'ATTESTE UNE AEM OU UN CERTIFICAT CONGES SPECTACLES : un contrat d'usage du spectacle. L'AEM est
/// l'attestation des annexes 8 et 10 (Unédic, circulaire 2016-25,
/// `atelier/reference/sources/unedic-circulaire-2016-25-annexes-8-10.txt`) ; le certificat Congés Spectacles atteste un
/// engagement du spectacle (D. 7121-41 du code du travail, `atelier/reference/sources/caisse-conges-affiliation/LISEZ-MOI.md`).
/// Le contrat qu'elles font entrer (`contrat_de_l_aem`, `contrat_du_certificat`) et le rapprochement (`Registre::pareils`)
/// la prennent ici ; un contrat depose sur la page des droits s'y confronte avec elle (`droits_des_pieces::retenues`).
pub(crate) const NATURE_ATTESTEE: NatureDeContrat = NatureDeContrat::CdduSpectacle;

/// Un certificat d'emploi Congés Spectacles ou une AEM en PDF, lus, et le rang de son fichier dans le tri. `c` : ce que
/// la piece dit de l'employeur, du salarie et du contrat, sous la forme d'un certificat (`aem_lu::Aem::commun`) ;
/// `aem` : ce que l'AEM dit de plus (les heures, les cachets, les jours, le numero d'objet, le statut, la naissance).
#[derive(Clone)]
struct Attestee {
    fichier: usize,
    c: import::certificat_lu::Certificat,
    aem: Option<import::aem_lu::Aem>,
}

impl Attestee {
    /// Son nom dans le compte rendu.
    fn nom(&self) -> &'static str {
        match &self.aem {
            Some(a) => a.formulaire.nom(),
            None => "certificat Congés Spectacles",
        }
    }

    /// La piece qu'elle est : dans la reponse, dans ce que l'import dit d'ou vient une valeur (et son `atteste_par`).
    fn piece(&self) -> Source {
        if self.aem.is_some() { Source::Aem } else { Source::Certificat }
    }

    /// Le numero d'objet qu'elle imprime : celui de l'AEM ; un certificat Congés Spectacles n'en imprime pas.
    fn objet(&self) -> Option<&NumeroObjetSpectacle> {
        self.aem.as_ref().and_then(|a| a.numero_objet.as_ref())
    }

    /// Le mois dont elle parle : celui de l'AEM, celui de la fin du certificat.
    fn mois(&self) -> Option<Mois> {
        self.aem.as_ref().and_then(|a| a.mois).or_else(|| self.c.periode.map(|p| p.fin().mois_civil()))
    }
}

/// La fiche d'un salarie que ses certificats donnent (`ls` dans l'ordre du temps : le plus recent l'emporte, champ par
/// champ) : son nom de naissance, son prenom, son NIR et sa cle, son adresse, son emploi et ce que le metier du
/// catalogue qu'il nomme donne (`statut_et_metier`), cadre ou non, et le debut de son premier contrat.
fn fiche_de_certificats(nir: &Nir, ls: &[&Attestee], idcc: Option<&droit::fiche::Idcc>) -> R<(ChampsSalarie, Vec<FauteDeCase>)> {
    let dernier = |g: &dyn Fn(&import::certificat_lu::Certificat) -> Option<String>| ls.iter().rev().find_map(|l| g(&l.c).filter(|x| !x.trim().is_empty()));
    let adresse = ls.iter().rev().find_map(|l| adresse_lue(&l.c.adresse));
    let mut fautes = Vec::new();
    let s = SalarieLu {
        nir_cle: ls.iter().rev().find_map(|l| l.c.cle_nir.clone()).or_else(|| droit::fiche::CleNir::du_nir(nir)),
        nom: dernier(&|c| c.identite.nom.clone()),
        prenom: dernier(&|c| c.identite.prenoms.clone()),
        // Le nom d'usage, que le certificat et l'AEM impriment ; le pseudonyme, le certificat seul.
        nom_usage: dernier(&|c| c.nom_usage.clone())
            .or_else(|| ls.iter().rev().find_map(|l| l.aem.as_ref().and_then(|a| a.nom_usage.clone()).filter(|x| !x.trim().is_empty()))),
        pseudonyme: dernier(&|c| c.pseudonyme.clone()),
        // L'AEM dit la date de naissance, et artiste ou technicien par sa case ; le certificat, ni l'un ni l'autre.
        date_naissance: ls.iter().rev().find_map(|l| l.aem.as_ref().and_then(|a| a.identite.naissance).and_then(|n| n.jour())),
        adresse: adresse.as_ref().map(|a| a.0.clone()).filter(|r| !r.is_empty()),
        code_postal: de_la_piece(adresse.as_ref().map(|a| CodePostal::d_une_piece(&a.1)), CaseSalarie::CodePostal, &mut fautes),
        commune: adresse.as_ref().map(|a| a.2.clone()),
        date_anciennete: ls.iter().filter_map(|l| l.c.periode.map(|p| p.debut())).min(),
        ..SalarieLu::de(nir)
    };
    let rc = ls.iter().rev().find_map(|l| l.c.cadre).map(|c| if c { droit::fiche::StatutCategorielRc::Cadre } else { droit::fiche::StatutCategorielRc::NonCadre });
    let statut = ls.iter().rev().find_map(|l| l.aem.as_ref().and_then(|a| a.statut));
    let emploi = dernier(&|c| c.emploi.clone());
    let femme = nir.sexe() == Some(droit::fiche::Sexe::Feminin);
    let metier = metier_dit(statut, rc, emploi.as_deref(), femme, idcc)?;
    let (fiche, f_fautes) = salarie_propose(s, &metier)?;
    fautes.extend(f_fautes);
    Ok((fiche, fautes))
}

/// La fiche de l'employeur qu'un certificat ou une AEM donne : son Siret, sa raison sociale, son numero d'adherent a la
/// Caisse des Congés Spectacles (la case « COMPTE » du certificat, « N° d'affiliation à la caisse de congés spectacles »
/// de l'AEM : `documents::conges_spectacles::CLE_ADHERENT`) ; l'AEM dit aussi le code APE, l'IDCC, le code postal et la
/// commune.
fn entreprise_du_certificat(p: &Attestee) -> R<(ChampsEntreprise, Vec<FauteDeCase>)> {
    use droit::fiche::CaseEntreprise as E;
    let c = &p.c;
    let aem = p.aem.as_ref();
    let mut fautes = Vec::new();
    let f = EntrepriseLue {
        naf: de_la_piece(aem.and_then(|a| a.ape.as_deref()).map(CodeNaf::d_une_piece), E::Naf, &mut fautes),
        idcc: aem.and_then(|a| a.idcc.clone()),
        code_postal: de_la_piece(aem.and_then(|a| a.employeur_code_postal.as_deref()).map(CodePostal::d_une_piece), E::CodePostal, &mut fautes),
        commune: aem.and_then(|a| a.employeur_commune.clone()),
        raison_sociale: c.employeur.raison_sociale.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(str::to_string),
        siren: c.employeur.siret.as_ref().map(droit::fiche::Siret::siren),
        nic: c.employeur.siret.as_ref().map(droit::fiche::Siret::nic),
        siret: c.employeur.siret.clone(),
        adherent: c.compte.clone(),
        ..EntrepriseLue::default()
    };
    let (fiche, f_fautes) = entreprise_proposee(f)?;
    fautes.extend(f_fautes);
    Ok((fiche, fautes))
}

/// Artiste ou technicien : la fiche qui existe, sinon celle que l'import cree (DSN, bulletin), sinon le metier du
/// catalogue que nomme l'emploi du certificat, sous la convention de l'import (`idcc`). `None` : rien ne le dit.
fn statut_de(ctx: &Contexte, par_nir: &HashMap<Nir, IdSalarie>, a_creer: &[ACreer], nir: &Nir, c: &import::certificat_lu::Certificat, idcc: Option<&droit::fiche::Idcc>) -> R<Option<Statut>> {
    if let Some(s) = par_nir.get(nir).and_then(|k| ctx.salaries.get(k)).and_then(|f| f.statut.dite()) {
        return Ok(Some(*s));
    }
    for s in a_creer.iter().filter_map(|a| a.donnees.salarie()) {
        if let (Some(statut), true) = (s.statut, s.nir.as_ref() == Some(nir)) {
            return Ok(Some(statut));
        }
    }
    let femme = nir.sexe() == Some(droit::fiche::Sexe::Feminin);
    Ok(metier_dit(None, None, c.emploi.as_deref(), femme, idcc)?.ecrit.statut)
}

/// Le contrat qu'une AEM en PDF atteste, tel qu'un engagement importe le porte (la forme du contrat d'une AEM deposee,
/// `import::ecrite`), et ce qu'il compte en mots : la periode du mois (`aem_lu::Aem::periode`), ses heures, ses
/// cachets isoles et groupes, ses jours, son brut et son numero d'objet, tels qu'imprimes. Une valeur que l'AEM ne dit
/// pas reste vide (une AEM lue sur une image, `aem_lu::lire_sur_image` : la personne la saisit) ; sans periode, pas de
/// contrat.
pub(crate) fn contrat_de_l_aem(a: &import::aem_lu::Aem, salarie: Option<IdSalarie>, copie: &NomDeFichier) -> R<(ContratLu, String)> {
    let Some(periode) = a.periode else {
        return Err(socle::refus!("l'AEM ne dit pas tout ce qu'un contrat demande"));
    };
    // Ce que l'AEM dit, et seulement cela : une colonne qu'elle ne porte pas reste vide (les cachets sont leur somme).
    // Une AER, un feuillet du GUSO comptent zero cachet quand leur case est vide ; une AEM dont aucune colonne de cachets ne se lit ne les dit pas.
    let cachets = (a.formulaire != Formulaire::Aem || a.cachets_isoles.is_some() || a.cachets_groupes.is_some()).then(|| a.cachets());
    let (heures, jours) = (a.heures, a.jours);
    let brut = a.brut.map(socle::grandeurs::Montant::au_centime);
    let pluriel = |n: String, plus_d_un: bool, mot: &str| format!("{} {}{}", n, mot, if plus_d_un { "s" } else { "" });
    use socle::grandeurs::ecrit::sans_zero::dit as nombre;
    let quoi: Vec<String> = [
        heures.filter(|n| *n > Heures::ZERO).map(|n| pluriel(nombre(n), n > Heures::UNE, "heure")),
        cachets.filter(|n| *n > Cachets::ZERO).map(|n| pluriel(nombre(n), n > Cachets::UN, "cachet")),
        jours.filter(|n| *n > Jours::ZERO).map(|n| pluriel(nombre(n), n > Jours::UN, "jour")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let plein = |x: &Option<String>| x.clone().filter(|s| !s.trim().is_empty());
    let mut c = ContratAtteste::vide(Attestation::Aem, Some(NATURE_ATTESTEE));
    c.numero_objet.clone_from(&a.numero_objet);
    (c.heures, c.cachets, c.jours, c.brut) = (heures, cachets, jours, brut);
    c.numero_attestation = plein(&a.numero);
    (c.fichier, c.page) = (Some(copie.clone()), Some(a.page as u64));
    let ligne = ContratLu { salarie, periode: Some(periode.into()), numero: None, contrat: c };
    Ok((ligne, if quoi.is_empty() { "aucune heure, aucun cachet, aucun jour".into() } else { quoi.join(", ") }))
}

/// Le contrat qu'un certificat atteste, tel qu'un engagement importe le porte, et ce qu'il compte en mots.
///
/// LE « NB JOURS OU CACHETS » : l'attestation des annexes 8 et 10 porte « le nombre d'heures de travail, ou le nombre
/// de cachets pour les artistes » (Unédic, circulaire 2016-25, `atelier/reference/sources/unedic-circulaire-2016-25-
/// annexes-8-10.txt`, l. 5802) ; le certificat n'a qu'une case pour les deux, et n'imprime pas laquelle. Inference :
/// pour un technicien, elle compte des jours. Pour un artiste, elle compte des cachets ou des jours (un artiste paye au
/// service de repetition n'a pas de cachet : le certificat que le logiciel fait y porte ses jours,
/// `documents::conges_spectacles::NombreDuCertificat::de`) : rien ne dit lesquels, et ni ses cachets, ni ses jours, ni ses
/// heures ne sont dits. Sans statut, rien ne le dit : pas de contrat. Les heures d'un technicien, que le certificat ne
/// porte pas, ne sont pas dites (aucun cachet : le cachet est une unite des seuls artistes) ; le brut est celui du
/// certificat, « arrondi à l'euro le plus proche ».
pub(crate) fn contrat_du_certificat(c: &import::certificat_lu::Certificat, statut: Option<Statut>, salarie: Option<IdSalarie>, copie: &NomDeFichier) -> R<(ContratLu, String)> {
    let (Some(periode), Some(nombre), Some(brut)) = (c.periode, c.nombre, c.brut) else {
        return Err(socle::refus!("le certificat ne dit pas tout ce qu'un contrat demande"));
    };
    // Le nombre du certificat prend ici son sens : les jours d'un technicien ; d'un artiste, rien ne le dit.
    let jours = match statut {
        Some(s) => nombre.jours_du_statut(s),
        None => {
            let emploi = match &c.emploi {
                Some(e) => format!("l'emploi « {} » ne nomme aucun métier du catalogue", e),
                None => "le certificat ne dit pas l'emploi".to_string(),
            };
            return Err(socle::refus!(
                "{} : le nombre de jours ou cachets ne dit pas si ce sont des cachets (artiste) ou des jours (technicien), le contrat n'est pas repris",
                emploi
            ));
        }
    };
    let (heures, cachets, quoi) = match jours {
        Some(n) => (None, Some(Cachets::ZERO), format!("{} jour{}", nombre.dit(), if n > Jours::UN { "s" } else { "" })),
        None => (None, None, format!("{} jours ou cachets, sans dire lesquels", nombre.dit())),
    };
    let brut = brut.au_centime();
    let mut a = ContratAtteste::vide(Attestation::Certificat, Some(NATURE_ATTESTEE));
    (a.heures, a.cachets, a.jours, a.brut) = (heures, cachets, jours, Some(brut));
    a.numero_certificat = c.numero.clone();
    a.base_conge = c.base_conge;
    a.atteste_le = c.signe_le;
    (a.fichier, a.page) = (Some(copie.clone()), Some(c.page as u64));
    Ok((ContratLu { salarie, periode: Some(periode.into()), numero: None, contrat: a }, quoi))
}

/// Les compteurs de chaque bulletin lu (`bulletin_lu::compteurs`), confrontes a ses cumuls avec ses freres : les autres
/// bulletins du meme salarie, du meme logiciel, dont la periode finit le meme mois (un meme bulletin lu deux fois, meme
/// numero et memes dates, n'en est pas un).
fn compter(lus: &mut [Lu], catalogues: R<&Catalogues>) {
    let comptes: Vec<R<Compteurs>> = lus
        .iter()
        .map(|l| {
            let freres: Vec<&BulletinLu> = lus
                .iter()
                .filter(|s| s.nir == l.nir && s.mois == l.mois && s.b.logiciel == l.b.logiciel)
                .filter(|s| (&s.b.numero, s.b.periode) != (&l.b.numero, l.b.periode))
                .map(|s| &s.b)
                .collect();
            bulletin_lu::compteurs(&l.b, &freres, catalogues.clone())
        })
        .collect();
    for (l, c) in lus.iter_mut().zip(comptes) {
        l.compteurs = c;
    }
}
