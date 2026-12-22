//! LA REPONSE DE L'IMPORT (`importation-apercu`, `importer`) : ce que l'apercu reprendrait, ou ce que l'import a repris,
//! telle que la page la lit -- le dossier fichier par fichier (`TriVu`), les declarations, les bulletins, les certificats
//! et les AEM en PDF lus, chaque fiche que l'import cree, complete ou laisse (`FicheImportee`), et leurs phrases
//! (`Importation::dire`, une fois tout ecrit).
//!
//! Ce que porte une fiche est la fiche proposee (`crate::proposee::FicheProposee`) ; la case d'un ecart et ce qui
//! complete une fiche, la valeur typee d'une case (`droit::fiche::ValeurDeCase`) ; ses anomalies, celles de sa
//! verification (`declarations::champs::Anomalie`).

use serde::Serialize;

use crate::proposee::FicheProposee;
use declarations::champs::Anomalie;
use droit::fiche::{CaseDeFiche, FicheNommee, NomDeFiche, ValeurDeCase};

use socle::ecran::{couleur_de_l_etat, EtatDEcran, Pastille};
use engagement::importe::{ContratLu, PaieLue};
use socle::date::{Jour, Periode};
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::mois::{Graphie, Mois};
use std::path::PathBuf;

// ------------------------------------------------------------------ les sorts

macro_rules! sorts {
    ($(#[$a:meta])* pub enum Sort { $($v:ident),* $(,)? }) => {
        $(#[$a])*
        pub enum Sort { $($v),* }

        impl Sort {
            /// Tous les sorts, dans leur ordre (celui de `ParSort`) : la declaration de l'enumeration les donne.
            pub const TOUS: [Sort; [$(Sort::$v),*].len()] = [$(Sort::$v),*];
        }
    };
}

sorts! {
    /// LE SORT D'UN FICHIER OU D'UNE PAGE DU DOSSIER (`import::bulletins`, la table de ses sorts).
    ///
    /// | sort | ce qu'il veut dire |
    /// |---|---|
    /// | `repris` | ce que le fichier porte entre dans l'apercu |
    /// | `deja_repris` | tout ce qu'il porte est deja dans l'historique (ou dans un autre fichier du dossier) |
    /// | `libelle_inconnu` | repris, mais une ligne au moins a un libelle que la table ne connait pas : gardee telle quelle |
    /// | `deja_saisi` | deja paye ici : un engagement valide a paye ce salarie sur une periode que la page chevauche (une page de bulletin qui ne complete aucune paie declaree), ou toutes les paies d'une DSN (celle que ce logiciel a faite) ; ce que la DSN dit d'autre se prend |
    /// | `autre_entreprise` | une piece (DSN, AEM, bulletin, certificat) dont le Siren n'est pas celui de la compagnie : lue, et laissee expres (rien n'en est repris) |
    /// | `entreprise_a_dire` | une piece d'une des entreprises du dossier, quand il en porte plusieurs et que la compagnie n'a pas dit laquelle elle est (rien n'en est lu) : une question a la compagnie, que le geste « Importer » lui pose, pas un defaut de lecture |
    /// | `incoherent` | une DSN sans Siren lisible (rien n'en est lu) ; la page contredit le reste (NIR qui contredit sa cle, plusieurs paies possibles, deux bulletins qui different) : non repris -- une page qui ne retombe pas sur ses propres totaux est reprise (le bulletin fait foi) |
    /// | `incomplet` | ce qui identifie le bulletin ne se lit pas : non repris |
    /// | `sans_texte` | aucun mot (lettres en traces, scan) : non repris |
    /// | `sans_entetes` | le rang d'en-tetes de son tableau (« Libellé », « Base », les parts) ne se trouve pas : non repris |
    /// | `ambigu` | la page se lit de deux facons (deux en-tetes, une colonne sans sa part, deux adresses de salarie) : non repris |
    /// | `annexe` | l'annexe d'un bulletin, qui en detaille les cotisations : rien a reprendre |
    /// | `contrat` | un contrat, que PuppetPaie l'ait fait (`tri::Sorte::Contrat`) ou un autre logiciel : l'import ne lit pas les contrats |
    /// | `non_reconnu` | ni DSN, ni AEM, ni PDF lisible, ni archive |
    /// | `doublon` | la copie exacte d'un autre fichier du dossier |
    /// | `archive` | un zip, ouvert : son contenu a son propre sort |
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Sort {
        Repris,
        DejaRepris,
        LibelleInconnu,
        DejaSaisi,
        AutreEntreprise,
        EntrepriseADire,
        Incoherent,
        Incomplet,
        SansTexte,
        SansEntetes,
        Ambigu,
        Annexe,
        Contrat,
        NonReconnu,
        Doublon,
        Archive,
    }
}

impl Sort {

    /// Les sorts d'une page, du plus grave au moins grave : un PDF de plusieurs pages prend le plus grave. Une page d'une
    /// autre entreprise passe apres ce qui n'est pas repris : un PDF qui en a une illisible reste `non_repris`. Une page
    /// dont la compagnie doit dire l'entreprise passe apres ce qui n'est pas repris, avant ce qui l'est : le fichier
    /// attend sa reponse.
    pub const GRAVITE: [Sort; 12] = [
        Sort::Incoherent,
        Sort::Incomplet,
        Sort::Ambigu,
        Sort::SansEntetes,
        Sort::SansTexte,
        Sort::EntrepriseADire,
        Sort::LibelleInconnu,
        Sort::Repris,
        Sort::DejaSaisi,
        Sort::AutreEntreprise,
        Sort::DejaRepris,
        Sort::Annexe,
    ];

    /// Les sorts qui laissent quelque chose a voir (l'editeur, la table de lecture) : le fichier n'est pas repris.
    pub fn non_repris(self) -> bool {
        matches!(self, Sort::Incoherent | Sort::Incomplet | Sort::Ambigu | Sort::SansEntetes | Sort::SansTexte | Sort::NonReconnu)
    }

    /// L'etat d'un sort (sa couleur) et ses mots, tels qu'on les lit : sur la pastille et dans le resume d'un PDF. Repris,
    /// fait ; repris sous reserve (un libelle que la table ne connait pas), a voir ; non repris parce que quelque chose
    /// manque ou se contredit (`non_repris`), refuse ; laisse expres (deja saisi, autre entreprise, annexe, contrat, doublon,
    /// archive ouverte), une information.
    pub fn en_mots(self) -> (EtatDEcran, &'static str) {
        match self {
            Sort::Repris => (EtatDEcran::Fait, "repris"),
            Sort::DejaRepris => (EtatDEcran::Fait, "déjà repris"),
            Sort::LibelleInconnu => (EtatDEcran::AFaire, "libellé inconnu"),
            Sort::DejaSaisi => (EtatDEcran::Information, "déjà saisi"),
            Sort::AutreEntreprise => (EtatDEcran::Information, "autre entreprise"),
            Sort::EntrepriseADire => (EtatDEcran::AFaire, "compagnie à dire"),
            Sort::Incoherent => (EtatDEcran::Refuse, "incohérent"),
            Sort::Incomplet => (EtatDEcran::Refuse, "incomplet"),
            Sort::SansTexte => (EtatDEcran::Refuse, "sans texte"),
            Sort::SansEntetes => (EtatDEcran::Refuse, "tableau introuvable"),
            Sort::Ambigu => (EtatDEcran::Refuse, "ambigu"),
            Sort::Annexe => (EtatDEcran::Information, "annexe"),
            Sort::Contrat => (EtatDEcran::Information, "contrat, non lu"),
            Sort::NonReconnu => (EtatDEcran::Refuse, "non reconnu"),
            Sort::Doublon => (EtatDEcran::Information, "doublon"),
            Sort::Archive => (EtatDEcran::Information, "archive"),
        }
    }
}

/// Une valeur par sort (un compte, une pastille), dans l'ordre des sorts.
#[derive(Debug, Clone, Serialize)]
pub struct ParSort<T> {
    pub repris: T,
    pub deja_repris: T,
    pub libelle_inconnu: T,
    pub deja_saisi: T,
    pub autre_entreprise: T,
    pub entreprise_a_dire: T,
    pub incoherent: T,
    pub incomplet: T,
    pub sans_texte: T,
    pub sans_entetes: T,
    pub ambigu: T,
    pub annexe: T,
    pub contrat: T,
    pub non_reconnu: T,
    pub doublon: T,
    pub archive: T,
}

impl<T> ParSort<T> {
    pub fn de(&mut self, s: Sort) -> &mut T {
        match s {
            Sort::Repris => &mut self.repris,
            Sort::DejaRepris => &mut self.deja_repris,
            Sort::LibelleInconnu => &mut self.libelle_inconnu,
            Sort::DejaSaisi => &mut self.deja_saisi,
            Sort::AutreEntreprise => &mut self.autre_entreprise,
            Sort::EntrepriseADire => &mut self.entreprise_a_dire,
            Sort::Incoherent => &mut self.incoherent,
            Sort::Incomplet => &mut self.incomplet,
            Sort::SansTexte => &mut self.sans_texte,
            Sort::SansEntetes => &mut self.sans_entetes,
            Sort::Ambigu => &mut self.ambigu,
            Sort::Annexe => &mut self.annexe,
            Sort::Contrat => &mut self.contrat,
            Sort::NonReconnu => &mut self.non_reconnu,
            Sort::Doublon => &mut self.doublon,
            Sort::Archive => &mut self.archive,
        }
    }
}

impl ParSort<usize> {
    /// Aucun fichier compte, de chaque sort.
    pub fn a_zero() -> Self {
        ParSort { repris: 0, deja_repris: 0, libelle_inconnu: 0, deja_saisi: 0, autre_entreprise: 0, entreprise_a_dire: 0, incoherent: 0, incomplet: 0, sans_texte: 0, sans_entetes: 0, ambigu: 0, annexe: 0, contrat: 0, non_reconnu: 0, doublon: 0, archive: 0 }
    }
}

// ------------------------------------------------------------------ d'ou vient une valeur

/// LA PIECE D'OU VIENT UNE VALEUR REPRISE : une piece de l'import (la DSN, un bulletin, un certificat, une AEM).
///
/// Pièce d'où vient une valeur reprise : la DSN, un bulletin, un certificat Congés Spectacles, une AEM ; écrite `dsn`,
/// `bulletin`, `certificat`, `AEM` (`nom()`), « DSN » sur une carte d'un mois importé (`import::mois`), `DSN`, `AEM`,
/// `certificats`, `bulletins` dans l'état de l'import (`routes::import`, une reprise). Que portent l'origine d'une
/// valeur de la réponse (`Origine`), un numéro d'objet que la DSN déclare (`dsn_aem::ObjetDeclare`), d'où vient chaque
/// montant d'une carte et la pièce qui y déclare la paie. Ce qui atteste un contrat
/// (`engagement::importe::Attestation`) est une autre notion : un contrat de l'historique garde la sienne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Dsn,
    Bulletin,
    Certificat,
    Aem,
}

impl Serialize for Source {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl Source {
    /// Son nom, tel que la reponse et le compte rendu l'ecrivent.
    pub fn nom(self) -> &'static str {
        match self {
            Source::Dsn => "dsn",
            Source::Bulletin => "bulletin",
            Source::Certificat => "certificat",
            Source::Aem => "AEM",
        }
    }

    /// La piece reprise, telle qu'une phrase la nomme : « la DSN reprise », « le bulletin repris »…
    pub fn reprise(self) -> &'static str {
        match self {
            Source::Dsn => "la DSN reprise",
            Source::Bulletin => "le bulletin repris",
            Source::Certificat => "le certificat Congés Spectacles repris",
            Source::Aem => "l'AEM reprise",
        }
    }
}

/// CE QUI ATTESTE UN CONTRAT, OU LA PAIE QU'UN BULLETIN COMPLETE : une piece de cet import (`Source`), ou l'historique
/// deja repris. Il s'ecrit par son nom, celui de la piece ou « historique ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attestant {
    Piece(Source),
    Historique,
}

impl Serialize for Attestant {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl Attestant {
    /// Son nom, tel que la reponse et le compte rendu l'ecrivent.
    pub fn nom(self) -> &'static str {
        match self {
            Attestant::Piece(p) => p.nom(),
            Attestant::Historique => "historique",
        }
    }
}

/// D'ou vient une valeur reprise : la DSN d'un mois, un bulletin (fichier, page), un certificat Congés Spectacles ou une
/// AEM (fichier, page, mois).
#[derive(Debug, Clone, Serialize)]
pub struct Origine {
    pub source: Source,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fichier: Option<CheminRelatif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mois: Option<Mois>,
}

impl Origine {
    pub fn dsn(mois: Option<Mois>) -> Origine {
        Origine { source: Source::Dsn, fichier: None, page: None, mois }
    }

    /// Un bulletin : son fichier et sa page, quand on les sait.
    pub fn bulletin(fichier: Option<CheminRelatif>, page: Option<usize>) -> Origine {
        Origine { source: Source::Bulletin, fichier, page, mois: None }
    }

    /// Une piece : ce qu'elle est, son fichier, sa page, son mois.
    pub fn piece(source: Source, fichier: CheminRelatif, page: usize, mois: Option<Mois>) -> Origine {
        Origine { source, fichier: Some(fichier), page: Some(page), mois }
    }

    /// « la DSN de mars 2025 », « le bulletin (x.pdf, page 2) », « l'AEM de mars 2025 (x.pdf) ».
    fn en_mots(&self) -> String {
        let fichier: String = self
            .fichier
            .iter()
            .map(|f| match self.page {
                Some(p) => format!(" ({}, page {})", f, p),
                None => format!(" ({})", f),
            })
            .collect();
        let de_mois: String = self.mois.iter().map(|m| format!(" {}", socle::texte::de(&m.libelle(Graphie::Accentuee)))).collect();
        match self.source {
            Source::Aem => format!("l'AEM{}{}", de_mois, fichier),
            Source::Certificat => format!("le certificat Congés Spectacles{}{}", de_mois, fichier),
            Source::Bulletin => format!("le bulletin{}", fichier),
            Source::Dsn => format!("la DSN{}", de_mois),
        }
    }
}

// ------------------------------------------------------------------ une fiche

/// Ou en est une fiche que l'import reprend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatFiche {
    ACreer,
    Existante,
    Creee,
    Completee,
    /// Une fiche de salarie a creer qui ne s'ecrit pas (`FicheImportee::mettre_de_cote`) : ni elle, ni ce que ses pieces
    /// attestent, qui ne se rattachent qu'a elle par son NIR.
    DeCote,
}

/// CE QUE L'IMPORT N'A PAS ECRIT D'UNE FICHE, ET POURQUOI : une fiche de salarie a creer qui reste de cote
/// (`FicheImportee::mettre_de_cote`), ou une fiche qui existe et refuse ce que l'import y ajoute
/// (`FicheImportee::garder_telle_quelle`). La fiche le montre dans ses fautes ; l'editeur le recoit en incident, la phrase
/// d'un refus masquee (elle peut porter une valeur lue).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FicheNonEcrite {
    /// Aucune de ses pieces ne dit son nom (ni nom, ni nom d'usage, ni pseudonyme) : une fiche neuve se nomme par lui.
    SansNom,
    /// Une fiche de salarie a creer dont l'ecriture a refuse, pour une raison d'elle seule : la phrase du refus.
    PasCreee(String),
    /// Une fiche qui existe et refuse ce que l'import y ajoute : la phrase du refus.
    PasCompletee(String),
}

impl FicheNonEcrite {
    /// Ce que la fiche montre.
    pub fn phrase(&self) -> String {
        match self {
            FicheNonEcrite::SansNom => "Aucune de ses pièces ne dit son nom : rien d'elle n'est repris.".to_string(),
            FicheNonEcrite::PasCreee(p) => format!("Elle n'est pas créée, ni ce que ses pièces attestent : {}", p),
            FicheNonEcrite::PasCompletee(p) => format!("Rien ne s'y ajoute : {}", p),
        }
    }
}

/// Une case vide d'une fiche qu'une piece remplit : sa valeur et d'ou elle vient.
#[derive(Debug, Clone, Serialize)]
pub struct Completee {
    pub champ: CaseDeFiche,
    pub valeur: ValeurDeCase,
    #[serde(flatten)]
    pub origine: Origine,
    pub dit: String,
}

/// Ce qu'une piece dit d'une case autrement que la fiche, et ou.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum DitPar {
    Dsn { dsn: ValeurDeCase, mois: Mois },
    Bulletin { bulletin: String, fichier: CheminRelatif, page: usize },
    Certificat { certificat: String, fichier: CheminRelatif, page: usize },
    Aem { aem: String, fichier: CheminRelatif, page: usize },
}

/// UN ECART : une case que la fiche dit, qu'une piece disait autrement ; la fiche fait foi.
#[derive(Debug, Clone, Serialize)]
pub struct Ecart {
    pub champ: CaseDeFiche,
    /// La case de la fiche, telle qu'elle est (un texte, ou une structure : la banque).
    pub fiche: ValeurDeCase,
    #[serde(flatten)]
    pub par: DitPar,
    pub dit: String,
}

impl Ecart {
    pub fn new(champ: impl Into<CaseDeFiche>, fiche: ValeurDeCase, par: DitPar) -> Ecart {
        let (ou, lu) = match &par {
            DitPar::Certificat { certificat, fichier, page } => (format!("le certificat ({}, page {}) disait", fichier, page), certificat.clone()),
            DitPar::Aem { aem, fichier, page } => (format!("l'AEM ({}, page {}) disait", fichier, page), aem.clone()),
            DitPar::Bulletin { bulletin, fichier, page } => (format!("le bulletin ({}, page {}) disait", fichier, page), bulletin.clone()),
            DitPar::Dsn { dsn, mois } => (format!("la DSN {} disait", socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee))), dsn.en_mots()),
        };
        let dit = format!("{} « {} », la fiche dit « {} » : la fiche fait foi", ou, lu, fiche.en_mots());
        Ecart { champ: champ.into(), fiche, par, dit }
    }
}

/// LA FICHE QUE L'IMPORT VISE : une fiche nommee (qui existe, ou que l'import vient d'ecrire), ou la sorte d'une fiche
/// encore a creer, qui n'a pas de cle. Elle s'ecrit en deux champs, `nom` et `cle` (la cle de la fiche nommee, `null`
/// pour l'entreprise et pour une fiche a creer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FicheVisee {
    Nommee(FicheNommee),
    ACreer(NomDeFiche),
}

impl FicheVisee {
    /// Le nom de la fiche.
    pub fn nom(&self) -> NomDeFiche {
        match self {
            FicheVisee::Nommee(f) => f.nom(),
            FicheVisee::ACreer(n) => *n,
        }
    }

    /// La fiche nommee ; une fiche a creer n'en est pas une.
    pub fn nommee(&self) -> Option<&FicheNommee> {
        match self {
            FicheVisee::Nommee(f) => Some(f),
            FicheVisee::ACreer(_) => None,
        }
    }
}

/// L'ecriture d'une `FicheVisee` : son nom, et la cle d'une fiche nommee.
#[derive(Serialize)]
struct FicheViseeEcrite<'a> {
    nom: NomDeFiche,
    cle: Option<&'a str>,
}

impl Serialize for FicheVisee {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let cle = match self {
            FicheVisee::Nommee(FicheNommee::Salarie(k)) => Some(k.as_str()),
            FicheVisee::Nommee(FicheNommee::Spectacle(k)) => Some(k.as_str()),
            FicheVisee::Nommee(FicheNommee::Entreprise) | FicheVisee::ACreer(_) => None,
        };
        FicheViseeEcrite { nom: self.nom(), cle }.serialize(s)
    }
}

/// UNE FICHE QUE L'IMPORT CREE, COMPLETE OU LAISSE, ou sur laquelle il a a redire.
#[derive(Debug, Clone, Serialize)]
pub struct FicheImportee {
    #[serde(flatten)]
    pub fiche: FicheVisee,
    pub libelle: String,
    pub etat: EtatFiche,
    pub ecarts: Vec<Ecart>,
    pub anomalies: Vec<Anomalie>,
    /// Ce que porte une fiche a creer.
    pub donnees: FicheProposee,
    pub completer: Vec<Completee>,
    /// La piece d'ou vient une fiche a creer, quand ce n'est ni une DSN ni un bulletin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lu_dans: Option<Origine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lu_dans_dit: Option<String>,
    /// Creee, completee ou deja la, faite ; a creer ou a completer, a faire.
    pub pastille: Pastille,
    /// CE QUI SE MONTRE DE SES ANOMALIES (`dire_ce_qui_se_montre`) : ses valeurs fausses, « <case> : <ce qui ne va
    /// pas> » ; une case vide n'est pas une faute (ce qu'un acte exige, « Pour démarrer » le dit apres l'import).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fautes: Vec<String>,
    /// CE QUE L'IMPORT N'A PAS ECRIT D'ELLE, et pourquoi (`FicheNonEcrite`) : la premiere de ses fautes
    /// (`dire_ce_qui_se_montre`), c'est la qu'elle se montre.
    #[serde(skip)]
    pub non_ecrite: Option<FicheNonEcrite>,
    /// ELLE S'OUVRE POUR SE COMPLETER : creee, nommee, avec une faute (`dire_ce_qui_se_montre`) ; le compte rendu de
    /// l'import en rend le geste (`routes::import`).
    #[serde(skip)]
    pub a_completer: bool,
}

impl FicheImportee {
    pub fn new(fiche: FicheVisee, libelle: &str, etat: EtatFiche, ecarts: Vec<Ecart>, anomalies: Vec<Anomalie>, donnees: &FicheProposee) -> FicheImportee {
        let mut f = FicheImportee {
            libelle: libelle.to_string(),
            etat,
            ecarts: Vec::new(),
            anomalies: Vec::new(),
            donnees: FicheProposee::vide(fiche.nom()),
            fiche,
            completer: Vec::new(),
            lu_dans: None,
            lu_dans_dit: None,
            pastille: Pastille::de(EtatDEcran::AFaire, "à créer"),
            fautes: Vec::new(),
            non_ecrite: None,
            a_completer: false,
        };
        f.ajouter_ecarts(ecarts);
        f.poser(donnees, anomalies);
        f
    }

    /// CE QUI SE MONTRE D'ELLE, une fois tout ce que l'import en dit pose : pourquoi elle reste de cote, puis ses fautes
    /// (ses anomalies de gravite `Erreur`, sous le libelle de leur case), et si elle s'ouvre pour se completer, creee et
    /// nommee, quand elle en a.
    pub fn dire_ce_qui_se_montre(&mut self) {
        // Une anomalie se dit sous le libelle de sa case ; celle d'une case sans libelle, sous son champ.
        let anomalies = self.anomalies.iter().filter(|a| a.gravite == declarations::champs::Gravite::Erreur).map(|a| match &a.libelle {
            Some(l) => format!("{} : {}", l, a.message),
            None => format!("{} : {}", a.champ, a.message),
        });
        self.fautes = self.non_ecrite.iter().map(FicheNonEcrite::phrase).chain(anomalies).collect();
        self.a_completer = self.etat == EtatFiche::Creee && self.fiche.nommee().is_some() && !self.fautes.is_empty();
    }

    /// UNE FICHE DE SALARIE A CREER RESTE DE COTE (`EtatFiche::DeCote`), pour la raison `pourquoi` : elle ne s'ecrit pas,
    /// ni ce que ses pieces attestent ; ses pieces restent dans `import/`, qu'un import d'apres relira.
    pub fn mettre_de_cote(&mut self, pourquoi: FicheNonEcrite) {
        self.etat = EtatFiche::DeCote;
        self.non_ecrite = Some(pourquoi);
    }

    /// UNE FICHE QUI EXISTE ET REFUSE CE QUE L'IMPORT Y AJOUTE reste telle qu'elle est : rien ne s'y ajoute, et elle le
    /// dit (`pourquoi`) ; ses pieces s'y rattachent comme avant.
    pub fn garder_telle_quelle(&mut self, pourquoi: FicheNonEcrite) {
        self.completer.clear();
        self.non_ecrite = Some(pourquoi);
    }

    /// Ce que porte la fiche a creer (ses cases, sans ses notes), et ses anomalies.
    pub fn poser(&mut self, donnees: &FicheProposee, anomalies: Vec<Anomalie>) {
        self.donnees = donnees.sans_notes();
        self.anomalies = anomalies;
    }

    /// Des anomalies de plus (une piece de plus qui la complete) : une anomalie deja dite ne se redit pas.
    pub fn ajouter_anomalies(&mut self, anomalies: Vec<Anomalie>) {
        for a in anomalies {
            if !self.anomalies.contains(&a) {
                self.anomalies.push(a);
            }
        }
    }

    /// Les ecarts d'une piece de plus : une case deja notee garde le sien (la DSN passe avant le bulletin).
    pub fn ajouter_ecarts(&mut self, ecarts: Vec<Ecart>) {
        for e in ecarts {
            if !self.ecarts.iter().any(|x| x.champ == e.champ) {
                self.ecarts.push(e);
            }
        }
    }

    /// Note ce qui serait complete et d'ou ca vient. Une case deja notee garde sa premiere origine
    /// (`completer::ajouter`).
    pub fn noter(&mut self, valeurs: &[(CaseDeFiche, ValeurDeCase)], origine: &Origine) {
        for (k, v) in valeurs {
            if !self.completer.iter().any(|c| c.champ == *k) {
                self.completer.push(Completee { champ: *k, valeur: v.clone(), origine: origine.clone(), dit: String::new() });
            }
        }
    }

    /// Le numero d'objet d'un spectacle a creer.
    pub fn numero_objet(&self) -> Option<&droit::fiche::NumeroObjetSpectacle> {
        self.donnees.spectacle().and_then(|s| s.numero_objet.as_ref())
    }

    /// La fiche s'ecrit-elle : a creer, ou existante avec des cases a completer.
    fn a_ecrire(&self) -> bool {
        self.etat == EtatFiche::ACreer || (self.etat == EtatFiche::Existante && !self.completer.is_empty())
    }

    /// Ou elle en est (`pastille`), d'ou elle vient (`lu_dans_dit`), chaque case qu'une piece remplit (`completer.dit`).
    fn dire(&mut self) {
        self.pastille = match self.etat {
            EtatFiche::Completee => Pastille::de(EtatDEcran::Fait, "complétée"),
            EtatFiche::Existante if !self.completer.is_empty() => Pastille::de(EtatDEcran::AFaire, "à compléter"),
            EtatFiche::Existante => Pastille::de(EtatDEcran::Fait, "existe déjà"),
            EtatFiche::Creee => Pastille::de(EtatDEcran::Fait, "créée"),
            EtatFiche::ACreer => Pastille::de(EtatDEcran::AFaire, "à créer"),
            EtatFiche::DeCote => Pastille::de(EtatDEcran::Refuse, "reste de côté"),
        };
        self.lu_dans_dit = self.lu_dans.as_ref().map(|o| format!("Lu dans {}", o.en_mots()));
        let completee = self.etat == EtatFiche::Completee;
        for c in &mut self.completer {
            c.dit = format!("{} « {} », lu dans {} : la case était vide", if completee { "a reçu" } else { "recevra" }, c.valeur.en_mots(), c.origine.en_mots());
        }
    }
}

// ------------------------------------------------------------------ le dossier, fichier par fichier

/// Ou en est la paie qu'un bulletin complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatPaie {
    Deja,
    Nouvelle,
    Completee,
}

/// Ou en est le contrat qu'une piece atteste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatContrat {
    Inconnu,
    Deja,
    Ecart,
    Nouveau,
}

/// UN ECART ENTRE UN BULLETIN ET LA PAIE QU'IL COMPLETE : le bulletin l'emporte (a voir), ou l'ecart est note. Les
/// montants (brut, nets, impot), le numero d'objet, l'activite du mois (cachets, heures, jours) et les dates du contrat ;
/// dit dans le compte rendu de l'import, et nulle part ailleurs.
#[derive(Debug, Clone, Serialize)]
pub struct EcartPaie {
    pub champ: ChampDEcart,
    /// D'ou vient la paie : la DSN, l'historique, ou le bulletin lui-meme.
    pub source: Attestant,
    pub valeur: String,
    pub bulletin: String,
    pub le_bulletin_l_emporte: bool,
    pub champ_dit: &'static str,
    pub pastille: Pastille,
}

/// CE QU'UN BULLETIN ET LA PAIE QU'IL COMPLETE PEUVENT DIRE AUTREMENT : chaque champ que l'import compare, et son
/// libelle, dans le tableau des ecarts comme dans la phrase de la page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampDEcart {
    Brut,
    NetImposable,
    NetAPayer,
    Pas,
    NumeroObjet,
    Cachets,
    Heures,
    Jours,
    Dates,
}

impl ChampDEcart {
    /// Le champ en mots.
    pub fn dit(self) -> &'static str {
        match self {
            ChampDEcart::Brut => "brut",
            ChampDEcart::NetImposable => "net imposable",
            ChampDEcart::NetAPayer => "net à payer",
            ChampDEcart::Pas => "prélèvement à la source",
            ChampDEcart::NumeroObjet => "numéro d'objet",
            ChampDEcart::Cachets => "cachets",
            ChampDEcart::Heures => "heures",
            ChampDEcart::Jours => "jours",
            ChampDEcart::Dates => "dates du contrat",
        }
    }
}

impl EcartPaie {
    pub fn new(champ: ChampDEcart, source: Attestant, valeur: String, gagne: bool, bulletin: String) -> EcartPaie {
        let champ_dit = champ.dit();
        let pastille = if gagne { Pastille::de(EtatDEcran::AFaire, "le bulletin l'emporte") } else { Pastille::de(EtatDEcran::Information, "noté") };
        EcartPaie { champ, source, valeur, bulletin, le_bulletin_l_emporte: gagne, champ_dit, pastille }
    }
}

/// Le salarie d'une page, ecrit comme une ligne lue l'ecrit ; une page qui n'en dit pas ne l'ecrit pas (`skip`).
fn ecrit_salarie_de_la_page<S: serde::Serializer>(salarie: &Option<Option<droit::contexte::IdSalarie>>, s: S) -> Result<S::Ok, S::Error> {
    match salarie {
        Some(cle) => engagement::importe::ecrit_salarie(cle, s),
        None => s.serialize_none(),
    }
}

/// Ce qu'une page dit d'elle-meme dans le compte rendu.
#[derive(Debug, Clone, Default, Serialize)]
pub struct InfosPage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logiciel: Option<engagement::importe::LogicielDUnBulletin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numero: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aem: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificat: Option<String>,
    /// Le salarie que la page paie, quand elle se rattache a un NIR : la cle de sa fiche, `None` tant qu'elle est a
    /// creer (`engagement::importe::ecrit_salarie`).
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "ecrit_salarie_de_la_page")]
    pub salarie: Option<Option<droit::contexte::IdSalarie>>,
    /// La periode qu'elle paie ou atteste.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periode: Option<Periode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mois: Option<Mois>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paie: Option<EtatPaie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrat: Option<EtatContrat>,
    pub ecarts: Vec<EcartPaie>,
    /// Ce que le compte des heures, des cachets et des jours a releve.
    pub compteurs: Vec<String>,
    /// Ce que la page dit d'elle-meme qui ne se retrouve pas : le bulletin fait foi.
    pub avertissements: Vec<String>,
    /// Le contrat du bulletin, quand un autre contrat atteste aux memes dates est garde.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrat_bulletin: Option<ContratLu>,
}

/// CE QUE L'EDITEUR LIT D'UNE PAGE NON REPRISE, et que la personne ne lit pas (Léandre, 20/12/2026 : « dans l'incident,
/// j'ai tout ce qu'il faut […] Mais il faut un message clair pour l'utilisateur ») : la page dit a la personne, en clair,
/// qu'elle n'est pas reprise ; l'incident porte ce qui sert a ameliorer le lecteur (`importation::incident`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PourLEditeur {
    /// Ce que le lecteur des bulletins n'a pas trouve sur la page (`bulletin_lu::Refus::raison`) : il part masque.
    Lecteur(String),
    /// Deux bulletins pour la meme paie, aux montants differents : comment ils se ressemblent, sans un montant.
    DeuxBulletins(DeuxBulletins),
}

/// Deux bulletins qu'un import rattache a la meme paie sans qu'ils disent les memes montants : ce qui les rapproche.
///
/// Ce qui rapproche deux bulletins qu'un import rattache à la même paie sans les mêmes montants, sans un montant : la
/// paie déclarée ou datée, leurs numéros, leur fichier, leur brut et leur net pareils ou non.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct DeuxBulletins {
    /// La paie qu'ils disent est une paie declaree en DSN ; sinon, leurs dates et leur numero seuls.
    pub paie_declaree: bool,
    pub numeros: NumerosImprimes,
    pub meme_fichier: bool,
    pub meme_brut: bool,
    /// Vide quand l'un des deux ne garde pas son net.
    pub meme_net: Option<bool>,
}

/// Les numeros que deux bulletins impriment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NumerosImprimes {
    Aucun,
    UnSeul,
    LesMemes,
    Differents,
}

impl NumerosImprimes {
    pub fn de(a: Option<&str>, b: Option<&str>) -> NumerosImprimes {
        match (a, b) {
            (None, None) => NumerosImprimes::Aucun,
            (Some(a), Some(b)) if a == b => NumerosImprimes::LesMemes,
            (Some(_), Some(_)) => NumerosImprimes::Differents,
            _ => NumerosImprimes::UnSeul,
        }
    }
}

/// Le compte rendu d'une page de PDF.
#[derive(Debug, Clone, Serialize)]
pub struct PageVu {
    pub page: usize,
    pub sort: Sort,
    pub raison: String,
    #[serde(flatten)]
    pub infos: InfosPage,
    /// « page 2 (mars 2025) ».
    pub page_dit: String,
    /// Ou se lit un ecart de la page : le fichier, et sa page s'il en a plusieurs.
    pub ou_dit: String,
    /// Ce qui part chez l'editeur, et ne s'affiche pas.
    #[serde(skip)]
    pub pour_l_editeur: Option<PourLEditeur>,
}

impl PageVu {
    pub fn new(page: usize, sort: Sort, raison: String, infos: InfosPage, pour_l_editeur: Option<PourLEditeur>) -> PageVu {
        PageVu { page, sort, raison, infos, page_dit: String::new(), ou_dit: String::new(), pour_l_editeur }
    }
}

/// Le compte rendu d'un fichier du dossier.
#[derive(Debug, Clone, Serialize)]
pub struct FichierVu {
    pub chemin: CheminRelatif,
    /// La sorte du fichier, au tri (`tri::Sorte::nom`).
    pub sorte: &'static str,
    pub pages: Vec<PageVu>,
    pub sort: Sort,
    pub raison: String,
    /// Le nom de sa copie sous `historique/bulletins/`, s'il est repris.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copie: Option<NomDeFichier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doublon_de: Option<CheminRelatif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive: Option<CheminRelatif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mois: Option<Mois>,
    /// D'ou il vient : une copie, une archive.
    pub de_dit: Option<String>,
    /// « 3 pages ».
    pub pages_dit: String,
}

impl FichierVu {
    /// Ses phrases : d'ou il vient, ses pages, ou se lit l'ecart d'une page.
    pub fn dire(&mut self) {
        self.de_dit = match (&self.doublon_de, &self.archive) {
            (Some(d), _) => Some(format!("(copie de {})", d)),
            (None, Some(a)) => Some(format!("(dans {})", a)),
            _ => None,
        };
        let nb = self.pages.len();
        self.pages_dit = socle::ecran::compte(nb, "page", "pages");
        for p in &mut self.pages {
            p.page_dit = match p.infos.mois {
                Some(m) => format!("page {} ({})", p.page, m.libelle(Graphie::Accentuee)),
                None => format!("page {}", p.page),
            };
            p.ou_dit = if nb > 1 { format!("{}, page {}", self.chemin, p.page) } else { self.chemin.to_string() };
        }
    }
}

/// Un fichier qui n'est pas repris, pour l'encart.
#[derive(Debug, Clone, Serialize)]
pub struct NonReprisVu {
    pub chemin: CheminRelatif,
    pub sort: Sort,
    pub raison: String,
}

/// CE QUI N'EST PAS REPRIS : chaque fichier et sa raison ; un import qui en laisse se rejoue (`phrase`).
#[derive(Debug, Clone, Serialize)]
pub struct NonRepris {
    pub fichiers: Vec<NonReprisVu>,
    pub phrase: &'static str,
}

/// Le dossier lu, fichier par fichier.
#[derive(Debug, Clone, Serialize)]
pub struct TriVu {
    /// Le dossier lu ; vide tant qu'aucun ne l'est (`aucun`).
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub dossier: PathBuf,
    pub fichiers: Vec<FichierVu>,
    /// Les fichiers, par sort.
    pub comptes: ParSort<usize>,
    pub total: usize,
    pub non_repris: Option<NonRepris>,
    /// Les entrees mises de cote au tri, sans etre lues (`tri::MiseDeCote::dit`).
    pub mises_de_cote: Vec<String>,
    /// « 12 fichiers dans le dossier d'import ».
    pub dit: String,
}

impl TriVu {
    /// Aucun dossier lu encore.
    pub fn aucun() -> TriVu {
        TriVu { dossier: PathBuf::new(), fichiers: Vec::new(), comptes: ParSort::a_zero(), total: 0, non_repris: None, mises_de_cote: Vec::new(), dit: String::new() }
    }
}

// ------------------------------------------------------------------ les pieces lues

/// Les bulletins lus : combien, de quand a quand, ce qu'ils ajoutent.
#[derive(Debug, Clone, Serialize)]
pub struct BlocBulletins {
    pub pages: usize,
    pub lus: usize,
    pub repris: usize,
    pub par_logiciel: std::collections::BTreeMap<String, usize>,
    /// Du premier jour au dernier que ses bulletins paient.
    pub periode: Option<Periode>,
    pub fiches_a_creer: usize,
    pub contrats_nouveaux: usize,
    pub contrats: Vec<ContratLu>,
    pub paies_nouvelles: usize,
    pub paies_completees: usize,
    pub paies: Vec<PaieLue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dit: Option<String>,
}

impl BlocBulletins {
    /// Aucun bulletin lu encore.
    pub fn aucun() -> BlocBulletins {
        BlocBulletins {
            pages: 0,
            lus: 0,
            repris: 0,
            par_logiciel: std::collections::BTreeMap::new(),
            periode: None,
            fiches_a_creer: 0,
            contrats_nouveaux: 0,
            contrats: Vec::new(),
            paies_nouvelles: 0,
            paies_completees: 0,
            paies: Vec::new(),
            dit: None,
        }
    }
}

/// Les certificats Congés Spectacles, ou les AEM en PDF, lus : combien, de quand a quand, ce qu'ils ajoutent, et ce qui
/// reste a saisir dans une fiche qu'ils creent.
#[derive(Debug, Clone, Serialize)]
pub struct BlocPieces {
    pub lus: usize,
    /// Du premier jour au dernier que ses pieces attestent.
    pub periode: Option<Periode>,
    pub contrats_nouveaux: usize,
    pub contrats: Vec<ContratLu>,
    pub confirmes: usize,
    pub fiches_a_creer: usize,
    pub reste_a_saisir: Vec<&'static str>,
    pub dit: String,
}

/// La copie de ce que l'import reprend, dans `historique/bulletins/`.
#[derive(Debug, Clone, Serialize)]
pub struct Copie {
    pub copies: usize,
    pub identiques: usize,
    /// Les noms deja copies avec un autre contenu : la copie est gardee telle quelle.
    pub differents: Vec<String>,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub dossier: PathBuf,
}

// ------------------------------------------------------------------ la reponse

/// CE QUE L'APERCU OU LA REPRISE D'UN DOSSIER REND (`importation-apercu`, `importer`).
#[derive(Debug, Clone, Serialize)]
pub struct Importation {
    pub phrase: socle::texte::Phrase,
    pub source: String,
    /// Les DSN lues, les fichiers d'AEM lus.
    pub dsn: usize,
    pub aem: usize,
    pub premier_mois: Option<Mois>,
    pub dernier_mois: Option<Mois>,
    /// Les fiches, que le compte rendu de l'import rend chacune avec son geste (`routes::import`).
    #[serde(skip)]
    pub entreprise: Option<FicheImportee>,
    #[serde(skip)]
    pub salaries: Vec<FicheImportee>,
    #[serde(skip)]
    pub spectacles: Vec<FicheImportee>,
    /// Les contrats attestes par les AEM deposees.
    pub contrats: usize,
    pub contrats_nouveaux: usize,
    pub contrats_du: Option<Jour>,
    pub contrats_au: Option<Jour>,
    pub contrats_sans_fiche: usize,
    pub avertissements: Vec<String>,
    pub rien_a_faire: bool,
    pub ecrit: bool,
    /// Les fichiers que l'import a ecrits, que le compte rendu de l'import rend dans ce qui le clot (`routes::import`).
    #[serde(skip)]
    pub fichiers: Vec<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copie: Option<Copie>,
    /// Le dossier lu, fichier par fichier, que l'ecran de l'import montre en son tableau (`routes::import`,
    /// `tableaux_du_tri`) : on ne le rend pas une seconde fois.
    #[serde(skip)]
    pub tri: TriVu,
    pub bulletins: BlocBulletins,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificats: Option<BlocPieces>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aem_pdf: Option<BlocPieces>,
    /// Les depots DSN que les retours deja releves attestent, entres au journal (`importer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depots_repris: Option<usize>,
    /// Ce que les DSN reprises ont pose dans la configuration (`importer`).
    pub parametrage: Vec<String>,
    pub declarations_dit: String,
    pub titre_dit: &'static str,
    /// LES CONTRATS QUE L'HISTORIQUE GAGNE (ou gagnerait) : les engagements importes qui portent un contrat atteste, apres
    /// moins avant (`routes::importation::ecrite`). Une piece et la DSN qui disent le meme contrat en font un ; les blocs
    /// (`contrats_nouveaux`) comptent chacune.
    #[serde(skip)]
    pub contrats_gagnes: usize,
    /// Ce que le bouton reprendrait, que le compte rendu de l'import dit dans ce qui le clot (`routes::import`).
    #[serde(skip)]
    pub reprendre: String,
    /// L'encart de ce qui est repris, ou qu'il n'y a rien a reprendre : fait.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encart: Option<Pastille>,
    /// La couleur de la phrase (`importer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub couleur: Option<&'static str>,
    /// Les individus que les DSN declarent et que l'import met de cote, le temps que la compagnie dise s'ils sont le
    /// salarie d'une fiche sans NIR (`QuestionDIdentite`) ; leurs questions, le compte rendu de l'import les dit dans ce
    /// qui le clot (`routes::import`).
    #[serde(skip)]
    pub identites: Vec<QuestionDIdentite>,
    /// Ce qu'une DSN reprise par cet import declare d'un contrat repris ou d'un matricule autrement que la carte ou la
    /// fiche, et ce qu'il en advient (`ValeurDeLaDsn`).
    pub dsn_fait_foi: Vec<ValeurDeLaDsn>,
}

/// CE QU'UNE DSN REPRISE DECLARE AUTREMENT QUE LE LOGICIEL : une valeur d'un contrat repris, ou un matricule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ValeurDeclaree {
    Contrat(ValeurDuContrat),
    Matricule(ValeurDuMatricule),
}

/// CE QU'UNE DSN REPRISE DECLARE D'UN CONTRAT DE PERMANENT REPRIS, ET QUE SA CARTE PORTE AUTREMENT : sa nature, son
/// debut, sa fin ou son numero ; ce que la carte porte (`avant`, vide si rien n'etait dit) et ce que la DSN declare
/// (`declaree`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "quoi", rename_all = "lowercase")]
pub enum ValeurDuContrat {
    Nature { avant: droit::natures::NatureDeContrat, declaree: droit::natures::NatureDeContrat },
    Debut { avant: Option<Jour>, declaree: Jour },
    Fin { avant: Option<Jour>, declaree: Jour },
    Numero { avant: Option<engagement::numeros::NumeroContrat>, declaree: engagement::numeros::NumeroContrat },
}

/// LE MATRICULE D'UNE FICHE QU'UNE DSN QUI ARRIVE DECLARE AUTREMENT (S21.G00.30.019 ;
/// `routes::importation::matricules`) : celui que la fiche porte (`avant`) et celui que la DSN declare (`declaree`) ;
/// ou le matricule donne d'office qu'une fiche cede a celui que la DSN declare pour un autre salarie (`pour`), et le
/// suivant qu'elle prend (`suivant`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "quoi")]
pub enum ValeurDuMatricule {
    #[serde(rename = "matricule")]
    Declare { avant: droit::fiche::Matricule, declaree: droit::fiche::Matricule },
    #[serde(rename = "matricule_cede")]
    Cede { avant: droit::fiche::Matricule, suivant: droit::fiche::Matricule, pour: String },
}

/// CE QU'IL ADVIENT D'UNE VALEUR QUE LA DSN DECLARE AUTREMENT. La DSN fait foi (Léandre, 18/11/2026) tant que rien
/// n'est parti d'ici : la carte prend la valeur declaree (`Completee` si elle n'en portait pas, `Remplacee` sinon), la
/// fiche le matricule declare a la place de celui qu'elle avait recu d'office, ou le suivant quand la DSN declare le sien
/// pour un autre salarie (`Remplacee`). Un engagement valide, ou dont quelque chose est parti, a deja dit ce contrat aux
/// organismes sous ce qu'il porte : un numero deja declare ne se recalcule pas (regle 4), et le debut, la fin, la nature
/// declares avec lui non plus ; une DSN partie d'ici a declare le matricule du salarie, ou le moteur a forme avec lui un
/// numero de contrat : rien ne se remplace et l'ecart se dit (`DejaDeclaree`). Un matricule qui n'a pas ete donne
/// d'office (saisi, lu d'une piece, deja remplace par une DSN) reste (`PasDOffice`). Un matricule declare qu'une de ces
/// fiches porte ne se pose pas (`DejaPorte`), ni celui que les pieces reprises donnent a plus d'un salarie (`EnDouble`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDeLaValeur {
    Completee,
    Remplacee,
    DejaDeclaree,
    PasDOffice,
    DejaPorte,
    EnDouble,
}

/// Une valeur d'un contrat repris ou un matricule que la DSN reprise declare autrement : le salarie, la valeur, son
/// sort, et ce que l'ecran en dit.
#[derive(Debug, Clone, Serialize)]
pub struct ValeurDeLaDsn {
    pub salarie: droit::contexte::IdSalarie,
    pub nom: String,
    #[serde(flatten)]
    pub valeur: ValeurDeclaree,
    pub sort: SortDeLaValeur,
    pub phrase: socle::texte::Phrase,
}

/// UNE QUESTION D'IDENTITE DE L'IMPORT : un individu qu'une DSN declare sous un NIR qu'aucune fiche ne porte (`nir`,
/// `qui`, tel que la DSN le nomme) ressemble au salarie d'une fiche qui n'a pas de NIR (`salarie`, `nom`). Un salarie ne
/// se rattache a sa DSN que par son NIR ; rapprocher par le nom serait deviner (regle 1), creer une seconde fiche en
/// silence doublerait la personne : l'import demande (`question`), et n'ecrit rien de cet individu tant que la
/// compagnie n'a pas repondu (`routes::importation::identite`).
#[derive(Debug, Clone, Serialize)]
pub struct QuestionDIdentite {
    pub nir: droit::fiche::Nir,
    pub qui: String,
    pub salarie: droit::contexte::IdSalarie,
    pub nom: String,
    pub question: socle::texte::Phrase,
}

/// « 3 bulletins » : `n` et le mot, au pluriel quand il le faut ; rien pour zero.
pub fn n_mots(n: usize, mot: &str) -> String {
    match n {
        0 => String::new(),
        1 => format!("1 {}", mot),
        n => format!("{} {}s", n, mot),
    }
}

impl Importation {
    /// Les fiches de la reponse : l'entreprise, les salaries, les spectacles.
    pub fn fiches_mut(&mut self) -> impl Iterator<Item = &mut FicheImportee> {
        self.entreprise.iter_mut().chain(self.salaries.iter_mut()).chain(self.spectacles.iter_mut())
    }

    /// LES PHRASES DE CE QUI EST REPRIS : les declarations, les bulletins, les certificats et les AEM en PDF lus, le
    /// dossier, ce que le bouton reprendrait, et pour chaque fiche ce qu'elle recoit d'une piece ; la pastille de chaque
    /// sort et l'encart. Une fois tout ecrit.
    pub fn dire(&mut self) {
        let ecrit = self.ecrit;
        let s = |k: usize| if k > 1 { "s" } else { "" };
        let creer = |k: usize| if ecrit { if k > 1 { " créées" } else { " créée" } } else { " à créer" };
        // Les declarations.
        // Une periode ne se dit qu'avec ses deux bornes.
        let periode: String = self.premier_mois.zip(self.dernier_mois).map(|(p, d)| format!(" ({} → {})", p.libelle(Graphie::Accentuee), d.libelle(Graphie::Accentuee))).into_iter().collect();
        let contrats_du_au: String = self.contrats_du.zip(self.contrats_au).map(|(du, au)| format!(" du {} au {}", du.jj_mm_aaaa(), au.jj_mm_aaaa())).into_iter().collect();
        let contrats = if self.contrats > 0 {
            format!(
                "{} contrat(s) attesté(s){} : {} {} à l'historique, {} déjà connu(s){}",
                self.contrats,
                contrats_du_au,
                self.contrats_nouveaux,
                if ecrit { "ajouté(s)" } else { "à ajouter" },
                self.contrats.saturating_sub(self.contrats_nouveaux + self.contrats_sans_fiche),
                if self.contrats_sans_fiche > 0 { format!(", {} sans fiche", self.contrats_sans_fiche) } else { String::new() }
            )
        } else {
            "aucun contrat attesté par une AEM".to_string()
        };
        self.declarations_dit = if self.dsn + self.aem > 0 {
            format!("{} DSN{}, {} fichier(s) AEM : {}.", self.dsn, periode, self.aem, contrats)
        } else {
            "Aucune DSN ni fichier d'AEM déposé dans le dossier.".to_string()
        };
        // Les bulletins.
        let b = &mut self.bulletins;
        b.dit = (b.pages > 0).then(|| {
            let ajouts: Vec<String> = [
                if b.paies_nouvelles > 0 { format!("{} paie{} qu'aucune DSN ne déclare", b.paies_nouvelles, s(b.paies_nouvelles)) } else { String::new() },
                if b.paies_completees > 0 {
                    let k = b.paies_completees;
                    format!("{} paie{} déclarée{} complétée{} (cotisations, coût employeur, lignes)", k, s(k), s(k), s(k))
                } else {
                    String::new()
                },
                if b.contrats_nouveaux > 0 { format!("{} contrat{} attesté{}", b.contrats_nouveaux, s(b.contrats_nouveaux), s(b.contrats_nouveaux)) } else { String::new() },
                if b.fiches_a_creer > 0 { format!("{} fiche{}{}", b.fiches_a_creer, s(b.fiches_a_creer), creer(b.fiches_a_creer)) } else { String::new() },
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
            let du: String = b.periode.map(|p| format!(" du {} au {}", p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa())).into_iter().collect();
            format!(
                "{} bulletin{} lu{} sur {} page{}{} ; {} {}{}.",
                b.lus,
                s(b.lus),
                s(b.lus),
                b.pages,
                s(b.pages),
                du,
                b.repris,
                if ecrit { "repris" } else { "à reprendre" },
                if ajouts.is_empty() { String::new() } else { format!(" : {}", ajouts.join(", ")) }
            )
        });
        // Les certificats Congés Spectacles et les AEM en PDF.
        for (c, piece, pieces, aucune) in [
            (&mut self.certificats, "certificat", "certificats", "Aucun certificat ne porte"),
            (&mut self.aem_pdf, "attestation", "attestations", "Aucune AEM ne porte"),
        ] {
            let Some(c) = c.as_mut() else { continue };
            let ajouts: Vec<String> = [
                if c.contrats_nouveaux > 0 { format!("{} contrat{} attesté{}", c.contrats_nouveaux, s(c.contrats_nouveaux), s(c.contrats_nouveaux)) } else { String::new() },
                if c.confirmes > 0 { format!("{} déjà attesté{} par une autre pièce", c.confirmes, s(c.confirmes)) } else { String::new() },
                if c.fiches_a_creer > 0 { format!("{} fiche{}{}", c.fiches_a_creer, s(c.fiches_a_creer), creer(c.fiches_a_creer)) } else { String::new() },
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
            let du: String = c.periode.map(|p| format!(" du {} au {}", p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa())).into_iter().collect();
            c.dit = format!(
                "{} {} lu{}{}{}.{}",
                c.lus,
                if c.lus > 1 { pieces } else { piece },
                s(c.lus),
                du,
                if ajouts.is_empty() { String::new() } else { format!(" : {}", ajouts.join(", ")) },
                if c.reste_a_saisir.is_empty() { String::new() } else { format!(" {}, et reste à saisir dans chaque fiche : {}.", aucune, c.reste_a_saisir.join(" ; ")) }
            );
        }
        // Le dossier, fichier par fichier.
        self.tri.dit = format!("{} fichier{} dans le dossier d'import", self.tri.total, s(self.tri.total));
        self.tri.fichiers.iter_mut().for_each(FichierVu::dire);
        self.titre_dit = if ecrit { "Repris" } else { "Serait repris" };
        // Ce que le bouton reprendrait.
        let nc = self.contrats_gagnes;
        let np = self.bulletins.paies_nouvelles + self.bulletins.paies_completees;
        let compte = |l: &[FicheImportee]| l.iter().filter(|f| f.a_ecrire()).count();
        let quoi: Vec<String> = [
            if self.entreprise.as_ref().is_some_and(FicheImportee::a_ecrire) { "la fiche de la compagnie".to_string() } else { String::new() },
            n_mots(compte(&self.salaries), "salarié"),
            n_mots(compte(&self.spectacles), "spectacle"),
            n_mots(nc, "contrat"),
            n_mots(np, "bulletin"),
        ]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect();
        self.reprendre = quoi.join(", ");
        self.fiches_mut().for_each(FicheImportee::dire);
        self.encart = (self.ecrit || self.rien_a_faire).then(|| Pastille::de(EtatDEcran::Fait, "repris"));
    }

    /// La phrase de l'apercu : ce que le dossier lu donne ; rien n'est ecrit.
    pub fn dire_l_apercu(&mut self) {
        self.dire();
        let b = &self.bulletins;
        let periode: String = b.periode.map(|p| format!(" (du {} au {})", p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa())).into_iter().collect();
        self.phrase = socle::phrase!(
            "Dans le dossier lu : {} bulletins lus{}, {} à reprendre, fiches à créer : {} ; DSN : {} ; AEM : {}. Rien n'est écrit.{}",
            b.lus,
            periode,
            b.repris,
            b.fiches_a_creer,
            self.dsn,
            self.aem,
            self.dire_les_identites()
        );
    }

    /// LES PERSONNES MISES DE COTE (`identites`), comptees une fois chacune : rien d'elles ne se reprend avant la
    /// reponse a leur question. Rien quand il n'y en a pas ; sinon la phrase commence par une espace.
    pub fn dire_les_identites(&self) -> String {
        let personnes: std::collections::HashSet<&droit::fiche::Nir> = self.identites.iter().map(|q| &q.nir).collect();
        match personnes.len() {
            0 => String::new(),
            1 => " Une personne déclarée dans la DSN ressemble à une fiche sans numéro de sécurité sociale : rien d'elle n'est repris avant votre réponse.".to_string(),
            n => format!(" {} personnes déclarées dans la DSN ressemblent à une fiche sans numéro de sécurité sociale : rien d'elles n'est repris avant votre réponse.", n),
        }
    }

    /// La couleur de la phrase d'un import fait.
    pub fn fait(&mut self) {
        self.couleur = Some(couleur_de_l_etat(EtatDEcran::Fait));
    }
}
