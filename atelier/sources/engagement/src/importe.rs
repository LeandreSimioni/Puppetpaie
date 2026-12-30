//! L'ENGAGEMENT IMPORTE : un engagement que l'import a tire des pieces d'un autre logiciel (les DSN deposees, les AEM,
//! les bulletins de paie). Il vit avec les autres, dans `engagements/AAAA-MM.json`, le fichier du mois ou il commence,
//! et porte `importe` (`Pieces`) : quand il a ete importe, le contrat qu'une AEM, un bulletin ou un certificat atteste
//! (`ContratAtteste`), et ce qui a ete verse, mois par mois (`PaieVersee`). Cette zone se lit et s'ecrit par sa forme,
//! et par elle seule (`Pieces::lire`, `Pieces::en_valeur`) ; l'engagement la lit une fois, avec son fichier
//! (`stock::Objet::importe`).
//!
//! Ses mois sont valides et leurs documents sont partis : ce qui en est parti, c'est l'import lui-meme (les pieces de
//! l'autre logiciel). SES MOIS REPRIS SE LISENT, ILS NE SE MODIFIENT PAS ET NE SE RECALCULENT JAMAIS : ils ne sont
//! aucun mois de la saisie (`stock::Objet::couvre`), donc aucun calcul ne les refait, aucune declaration ni aucun
//! document qui part ne les prend (un calcul d'un autre mois lit ce qu'ils ont verse : `reprises_du_salarie`) ; l'ecran ne peut ni les reecrire ni en poser un double (`stock::ecrire_la_carte`). Son numero de
//! contrat est celui que la DSN deposee lui a donne (S21.G00.40.009), jamais un numero tire : il compte parmi les
//! numeros pris (`numeros`).
//!
//! UN CONTRAT DE PERMANENT EST UN ENGAGEMENT, QU'IL AIT COMMENCE AILLEURS OU ICI. Les bulletins d'un permanent attestent
//! chacun le mois qu'ils paient, tous du meme contrat : ils font un engagement importe, dont ses paies sont les mois.
//! Paye le dernier mois repris et sans terme avant le mois qui suit (`continue_ici`), il continue ici : il vit dans le
//! fichier de son premier mois neuf (`ecrire_tous`), son mois d'entree, et ce mois et les suivants se saisissent et
//! se calculent comme ceux de tout engagement, sous la meme identite et le meme numero -- la DSN declare le contrat
//! sous le numero (S21.G00.40.009) et la date de debut (.001) que l'ancien logiciel lui a donnes, reportes a
//! l'identique d'une DSN a la suivante (`norme-dsn/texte/bloc-S21.G00.40.txt` ; cahier technique § 2.1.2,
//! `norme-dsn/texte/chapitre-2-principes-de-constitution.txt`). Il ne se modifie pas avant ce mois : ce qui le definit
//! se lit a partir de lui.
//!
//! Ce qui le lit : les cumuls des annexes 8 et 10 (`cumul`, par ce que le contrat atteste), le mois tenu avant
//! PuppetPaie (`contrats_lus`, `paies_lues` : un contrat atteste, une paie versee), les etats, qui lisent chacune de
//! ses paies dans les mots du moteur (`Importe::paie`, par `etats::verses_du_mois`), et les calculs qui lisent le
//! salaire d'un autre mois, qui lisent ses paies telles que les pieces les disent, sans rien en calculer
//! (`reprises_du_salarie`, par `variables::VariablesDUnePaie::versees`). L'import manipule les memes formes,
//! avec les bornes de leur engagement (`ContratLu`, `PaieLue`), de la lecture des pieces a l'ecriture (`Neuf`).

use std::collections::BTreeMap;

use droit::assiette::Assiette;
use droit::base_assujettie::BaseAssujettie;
use droit::bulletins::LogicielDUnBulletin;
use droit::fiche::{Lue, NumeroObjetSpectacle};
use droit::natures::NatureDeContrat;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::numeros::NumeroContrat;
use crate::saisie::Carte;
use crate::stock::{self, Objet};
use droit::contexte::{Contexte, IdSalarie, LuDeLaCompagnie};
use socle::date::{Jour, PeriodeOuverte};
use socle::echec::R;
use socle::fichiers::NomDeFichier;
use socle::mois::Mois;
use socle::grandeurs::{sans_zero, Cachets, Heures, Jours, Montant, Taux};

/// L'ecran ou se dit ce que les pieces reprises taisent (Configuration, « Reprendre l'historique »).
macro_rules! reprendre_l_historique {
    () => {
        droit::page!(Import)
    };
}
/// Le libelle du geste qui donne le salaire brut d'une paie reprise que ses pieces taisent (`PaieVersee::brut_dit`).
macro_rules! donner_le_brut {
    () => {
        "Donner le salaire brut"
    };
}
/// LE GESTE QUI DONNE LE SALAIRE BRUT D'UNE PAIE REPRISE, tel que son bouton le dit (`routes::importation::brut`).
pub const DONNER_LE_BRUT: &str = donner_le_brut!();
/// Ou ce geste se fait, tel que la personne le voit : ce que nomme le refus d'un montant de l'annee qu'une reprise sans
/// brut empeche de compter.
pub const OU_DONNER_LE_BRUT: &str = concat!(reprendre_l_historique!(), " › ", donner_le_brut!());
/// Ou se dit ce que les pieces reprises taisent d'un contrat (sa nature, le motif d'un CDD : la route
/// `importation-nature`), tel que la personne le voit : ce que nomment les refus qui en ont besoin.
pub const OU_DIRE_LE_CONTRAT: &str = reprendre_l_historique!();

// ------------------------------------------------------------------ la forme

/// LA ZONE `importe` D'UN ENGAGEMENT : le jour de l'import, le contrat atteste, s'il l'est, et les paies versees, par
/// mois (`AAAA-MM`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pieces {
    pub le: Jour,
    pub contrat: Option<ContratAtteste>,
    pub paies: BTreeMap<Mois, PaieVersee>,
}

/// La piece qui atteste un contrat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Attestation {
    #[serde(rename = "AEM")]
    Aem,
    #[serde(rename = "bulletin")]
    Bulletin,
    #[serde(rename = "certificat")]
    Certificat,
}

/// CE QU'UNE AEM, UN BULLETIN OU UN CERTIFICAT CONGES SPECTACLES ATTESTE DU CONTRAT (ses bornes sont celles de
/// l'engagement) : ce qu'il compte, son brut, son numero d'objet, la piece et sa page. Le contrat entier d'un permanent ne
/// garde ni compteurs, ni brut, ni piece : ce qu'un bulletin atteste de son seul mois reste a la paie de ce mois.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContratAtteste {
    pub atteste_par: Attestation,
    pub numero_objet: Option<NumeroObjetSpectacle>,
    /// Ses compteurs : des cachets entiers (`Cachets`) ; des heures et des jours qui peuvent ne pas l'etre (une paie
    /// d'un permanent que le registre de l'import compte au mois porte les heures que sa DSN declare, `151.67` :
    /// `import::attestes`), en nombre JSON, entier quand ils le sont.
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub heures: Option<Heures>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::entier::option::serialize")]
    pub cachets: Option<Cachets>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub jours: Option<Jours>,
    /// Les heures d'enseignement que les heures comptent (annexe 10).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub heures_enseignement: Option<Heures>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub brut: Option<Montant>,
    /// La base conge qu'un certificat Congés Spectacles porte, pour le contrat entier.
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub base_conge: Option<Montant>,
    /// La nature du contrat, que la piece atteste (`ContratAtteste::vide`) ou qui a ete dite ; `None` : elle reste a dire
    /// (le bulletin d'un permanent ne la porte pas : elle se demande apres l'import, `import::nature`).
    pub nature: Option<NatureDeContrat>,
    pub numero_bulletin: Option<String>,
    /// Le numero du contrat qu'un bulletin imprime (il se lit, il ne se tire pas : regle 4).
    pub numero_contrat: Option<NumeroContrat>,
    pub numero_attestation: Option<String>,
    pub numero_certificat: Option<String>,
    /// Le jour que la piece porte (sa signature), tel qu'il s'y lit.
    pub atteste_le: Option<Jour>,
    /// La copie de la piece, sous `historique/bulletins/`, et sa page.
    pub fichier: Option<NomDeFichier>,
    pub page: Option<u64>,
    pub importe_le: Option<Jour>,
}

/// CE QUI RECONNAIT UNE PAIE VERSEE D'UN IMPORT A L'AUTRE, ET CE QUI L'A DECLAREE : le numero du contrat que la DSN
/// deposee declare (S21.G00.51.010) ; sinon un bulletin seul, par le numero qu'il imprime (le texte d'autrui), ou, s'il
/// n'en imprime pas, par sa copie (sous `historique/bulletins/`) et sa page quand la copie en a plusieurs. Elle s'ecrit
/// avec son origine : `{"dsn": "<numero>"}`, `{"bulletin": "<numero imprime>"}`, `{"copie": {"fichier", "page"}}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum CleDePaieVersee {
    Dsn(NumeroContrat),
    Bulletin(String),
    Copie { fichier: NomDeFichier, page: Option<u64> },
}

impl CleDePaieVersee {
    /// Le numero du contrat qu'une DSN deposee declare ; aucun : un bulletin seul l'a declaree.
    pub fn numero_declare(&self) -> Option<&NumeroContrat> {
        match self {
            CleDePaieVersee::Dsn(n) => Some(n),
            CleDePaieVersee::Bulletin(_) | CleDePaieVersee::Copie { .. } => None,
        }
    }

    /// Un bulletin seul l'a-t-il declaree (par son numero ou par sa copie) ?
    pub fn d_un_bulletin(&self) -> bool {
        self.numero_declare().is_none()
    }

    /// Ce que la page en montre (la carte d'un engagement importe) : le numero declare, `bulletin <numero>`, ou la copie
    /// et sa page.
    pub fn dite(&self) -> String {
        match self {
            CleDePaieVersee::Dsn(n) => n.to_string(),
            CleDePaieVersee::Bulletin(n) => format!("bulletin {}", n),
            CleDePaieVersee::Copie { fichier, page: Some(p) } => format!("{} page {}", fichier, p),
            CleDePaieVersee::Copie { fichier, page: None } => fichier.to_string(),
        }
    }
}

/// Les paies d'un import se rangent dans l'ordre de ce qu'elles disent (`dite`) ; deux origines qui le disent pareil (un
/// numero declare « bulletin 12345 » et le bulletin 12345), dans l'ordre de leur origine.
impl Ord for CleDePaieVersee {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        let rang = |c: &CleDePaieVersee| match c {
            CleDePaieVersee::Dsn(_) => 0,
            CleDePaieVersee::Bulletin(_) => 1,
            CleDePaieVersee::Copie { .. } => 2,
        };
        self.dite().cmp(&autre.dite()).then_with(|| rang(self).cmp(&rang(autre)))
    }
}

impl PartialOrd for CleDePaieVersee {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

/// CE QUI A ETE VERSE UN MOIS : ce que la DSN deposee declare (bloc 50, ses bases du bloc 78), complete par le bulletin
/// de ce mois, qui fait foi sur ce qu'il imprime (`import::bulletins::completer`). `contrat` est ce qui la reconnait d'un
/// import a l'autre, et dit qui l'a declaree (`CleDePaieVersee`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaieVersee {
    pub contrat: CleDePaieVersee,
    pub nir: Option<droit::fiche::Nir>,
    pub numero_objet: Option<NumeroObjetSpectacle>,
    /// Les dates du contrat qu'elle paie (S21.G00.40.001, .010 : un CDI n'a pas de fin), quand une piece les dit.
    pub periode: Option<socle::date::PeriodeOuverte>,
    /// La quotite que la DSN deposee declare pour le contrat (S21.G00.40.013), dans l'unite de 40.011.
    pub quotite: Option<droit::natures::QuotiteDuContrat>,
    /// Le motif de recours que la DSN deposee declare pour le contrat (S21.G00.40.021).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motif_recours: Option<droit::natures::MotifDeRecours>,
    /// La nature du contrat d'usage que la DSN deposee declare (S21.G00.40.007 et .021 : `droit::natures::d_usage_declaree`) ;
    /// `None` : elle n'en declare pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nature: Option<NatureDeContrat>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub brut: Option<Montant>,
    /// Ses nets et son prelevement a la source, que la DSN deposee (bloc 50) ou son bulletin disent.
    pub nets: Nets,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub net_a_payer: Option<Montant>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub net_avant_impot: Option<Montant>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub net_social: Option<Montant>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub cotisations_salariales: Option<Montant>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub cotisations_patronales: Option<Montant>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub cout_employeur: Option<Montant>,
    pub verse_le: Option<Jour>,
    /// Le depot de la DSN qui la declare, et la copie de son fichier.
    pub depose_le: Option<Jour>,
    pub fichier: Option<NomDeFichier>,
    /// L'ETABLISSEMENT QUE LA DSN DEPOSEE DECLARE (S21.G00.11.001, « l'etablissement de rattachement administratif du
    /// salarie », `norme-dsn/texte/bloc-S21.G00.11.txt` : une DSN par etablissement) : celui de la paie, comme celui
    /// qu'un engagement d'ici dit (`Engagement::etablissement`). Vide : aucune DSN lue ne la declare (un bulletin seul) ;
    /// un nouvel import des pieces restees dans `import/` le relit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etablissement: Option<droit::fiche::Nic>,
    /// Les bases assujetties que la DSN declare, par code du bloc 78.
    #[serde(with = "bases_en_texte")]
    pub bases: BTreeMap<BaseAssujettie, Montant>,
    /// L'ASSIETTE DE LA TAXE D'APPRENTISSAGE QUE LA DSN DEPOSEE DECLARE pour le contrat : la somme des 81.003 de ses
    /// cotisations « 130 - Part principale de la taxe d'apprentissage » (`norme-dsn/texte/bloc-S21.G00.81.txt` l. 286,
    /// 406-434 ; `declarations::dsn_lue::PaieDuContrat::taxe_apprentissage`). Vide : la DSN n'en declare pas, aucune DSN
    /// ne declare la paie (un bulletin, une AEM), ou une paie rangee avant que l'import la garde ; un nouvel import des
    /// pieces restees dans `import/` la remplit.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "socle::grandeurs::ecrit::texte::option::serialize",
        deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize"
    )]
    pub assiette_taxe_apprentissage: Option<Montant>,
    /// LE SALAIRE BRUT QUE LA COMPAGNIE DIT d'une paie dont les pieces ne le disent pas (`routes::importation::brut`,
    /// Configuration, « Reprendre l'historique ») : ce qui est ecrit sur ses papiers. Il s'ecrit a cote de ce que les
    /// pieces disent, jamais dans `brut` (les pieces sont en lecture seule), et ne le remplace pas : une piece qui dit le
    /// brut fait foi (`brut_lu`). Vide : la compagnie n'a rien dit, ou une paie rangee avant que la cle existe (elle se lit
    /// vide).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "socle::grandeurs::ecrit::texte::option::serialize",
        deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize"
    )]
    pub brut_dit: Option<Montant>,
    /// L'ASSIETTE DE LA CSG QUE LA COMPAGNIE DIT d'une paie dont les pieces ne la disent pas, comme `brut_dit` : la taxe sur
    /// les salaires la lit (`chiffres`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "socle::grandeurs::ecrit::texte::option::serialize",
        deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize"
    )]
    pub base_csg_dite: Option<Montant>,
    /// LA BASE DE SES COTISATIONS QUE LA COMPAGNIE DIT d'une paie abattue dont les pieces ne la disent pas, comme `brut_dit` :
    /// elle remplace celle que le moteur calcule (`chiffres`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "socle::grandeurs::ecrit::texte::option::serialize",
        deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize"
    )]
    pub base_cotisations_dite: Option<Montant>,
    /// CE QUE LE BULLETIN COMPTE AUTREMENT QUE LA PIECE QUI DECLARE LA PAIE, a cote d'elle, et si la compagnie l'a retenu
    /// (`ActiviteDuBulletin`). Vide : les deux comptent pareil, aucun bulletin, ou une paie rangee avant que la cle existe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activite_du_bulletin: Option<ActiviteDuBulletin>,
    /// L'ACTIVITE DU MOIS (heures, cachets, jours) : ce que la DSN deposee declare du travail remunere du contrat pour le
    /// mois (S21.G00.53 de type 01, `bloc-S21.G00.53.txt` : le « temps alloue par le salarie a un type d'activite »,
    /// « valorise par periode de paie » et « rattache a un et un seul contrat » ; lu par `declarations::dsn_lue::Mesures`,
    /// le rappel d'une periode anterieure hors du compte), tel qu'elle l'ecrit, au centieme pres : des heures en unites
    /// 10 (« heure ») et 35 (« heures intermittents du spectacle »), des jours en unite 12 (« journee »), des cachets en
    /// unites 36, 37 et 39 (« cachets groupes », « cachets isoles », « cachet ») ; une mesure nulle ne dit rien. Le bulletin du mois d'un permanent les remplace par
    /// ce qu'il imprime (`routes::importation::bulletins`) ; celui d'un intermittent n'y remplit que ce que la DSN tait. Ce que l'AEM, le bulletin ou
    /// le certificat d'un contrat d'usage atteste est au contrat entier (`ContratAtteste`) ; lequel l'emporte pour un
    /// mois, `activite_du_mois` le dit.
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub heures: Option<Heures>,
    /// LA DUREE DU TRAVAIL QUE LE BULLETIN IMPRIME en en-tete (« Durée du travail : 151,67 h ») : le nombre d'heures de
    /// travail auquel le salaire se rapporte (C. trav. R. 3243-1, 5°), quand il ne l'imprime pas sur sa ligne de
    /// salaire (« Salaire mensuel de base »).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "socle::grandeurs::ecrit::texte::option::serialize",
        deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize"
    )]
    pub duree_du_travail: Option<Heures>,
    /// L'ABATTEMENT QUE LE BULLETIN IMPRIME en en-tete (« Abattement : 21 »), en pourcent : la deduction forfaitaire
    /// specifique que l'ancien logiciel a appliquee (arrete du 4 septembre 2025, art. 9). Vide : il n'en imprime pas, ou
    /// une paie rangee avant qu'elle le porte.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "socle::grandeurs::ecrit::texte::option::serialize",
        deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize"
    )]
    pub abattement: Option<socle::grandeurs::Taux>,
    /// Les cachets du mois, ecrits comme les heures : la DSN les declare en decimal (« 3.00 »).
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub cachets: Option<Cachets>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub jours: Option<Jours>,
    pub spectacle: Option<String>,
    pub analytique: Option<String>,
    pub lignes: Vec<LigneImprimee>,
    /// Les jours travailles que le bulletin imprime, en periodes.
    pub dates: Vec<socle::date::Periode>,
    /// Les lignes de cotisation du bulletin ; `None` : aucun bulletin ne les a donnees.
    pub cotisations: Option<Vec<CotisationImprimee>>,
    /// L'emploi que CE bulletin imprime, en champs de la fiche (`import::bulletins::statut_et_metier`) : celui de
    /// l'engagement importe.
    pub emploi_imprime: Option<droit::emplois::EmploiEngagement>,
    /// L'EMPLOI QUE LA DSN DEPOSEE DECLARE POUR LE CONTRAT (bloc S21.G00.40, `declarations::dsn_lue::EmploiDeclare::du_salarie` :
    /// sans ce que la nature du contrat fixe), en champs de la fiche ; la DSN ne dit pas le statut d'artiste ou de
    /// technicien, qui reste vide (`statut`). Vide : aucune DSN lue ne declare la paie (un bulletin seul), ou elle ne dit
    /// rien de l'emploi ; un nouvel import des pieces restees dans `import/` le relit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emploi_declare: Option<droit::emplois::EmploiEcrit>,
    pub bulletin: Option<BulletinSource>,
    pub importe_le: Option<Jour>,
}

/// LES NETS D'UNE PAIE VERSEE ET SON PRELEVEMENT A LA SOURCE, tels que le bloc 50 d'une DSN les dit du versement : ses
/// nets (.002, .004) et son prelevement (.006 a .008 : le taux, son type et son identifiant ; .009 : l'impot preleve).
/// Le bloc n'a pas de numero de contrat (`bloc-S21.G00.50.txt`) : ces montants ne sont ceux d'un contrat que si le
/// versement ne paie que lui, et lui seul (`declarations::dsn_lue::PaieDuContrat::nets`). Une paie versee les porte
/// (`PaieVersee::nets`), son bulletin completant ce que la DSN tait. Ce qu'une piece tait est vide.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nets {
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub net_imposable: Option<Montant>,
    /// Le net verse (50.004), qui n'est pas le net a payer.
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub net_verse: Option<Montant>,
    pub taux_pas: Option<droit::pas::TauxDePas>,
    pub type_pas: Option<droit::type_taux_pas::TypeDeTauxPas>,
    pub identifiant_pas: Option<droit::pas::IdentifiantDuTauxPas>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub pas: Option<Montant>,
}

/// Une ligne de remuneration que le bulletin imprime ; `rubrique` : celle du catalogue a laquelle l'import l'a rattachee,
/// et `paiement`, sa quantite et son taux dans l'unite de cette rubrique, quand le bulletin les imprime
/// (`ligne::PaiementDeLigne::imprime`). Une ligne sans rubrique ne garde que son libelle et son montant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LigneImprimee {
    pub libelle: String,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub montant: Option<Montant>,
    pub soumis: bool,
    pub rubrique: Option<droit::catalogue::CodeDeRubrique>,
    pub paiement: Option<crate::ligne::PaiementDeLigne>,
    /// Les heures d'une unite que son libelle dit (« Journée(s) de 7 Heures »), d'apres la table de lecture.
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub heures: Option<socle::grandeurs::HeuresParUnite>,
    /// LES HEURES DE TRAVAIL QU'ELLE IMPRIME, toutes ensemble, telles qu'imprimees (« 2 services de répétition (8 h) » :
    /// 8 h ; C. trav. R. 3243-1, 5°). Vide : elle n'en imprime pas, ou une paie rangee avant qu'elle les porte.
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub heures_imprimees: Option<socle::grandeurs::Heures>,
}

impl LigneImprimee {
    /// SES HEURES PAR UNITE, pour la saisie qui la refait (qui ne porte que des heures par unite :
    /// `droit::catalogue::Rubrique::heures_par_unite`) : celles que son libelle dit ; sinon le total qu'elle imprime,
    /// partage sur sa quantite (`QuantiteDeLigne::partage`).
    pub(crate) fn heures_par_unite(&self) -> Option<socle::grandeurs::HeuresParUnite> {
        self.heures.or_else(|| self.heures_imprimees.zip(self.paiement.and_then(|p| p.quantite())).and_then(|(total, q)| q.partage(total)))
    }

    /// LE RATTACHEMENT D'UNE LIGNE IMPRIMEE, le seul : sa ligne de remuneration, quand l'import l'a rattachee a une
    /// rubrique et qu'elle dit son montant, meme sans quantite ni taux (un forfait n'a pas de quantite) : ce montant, tel
    /// quel, et ce qu'elle paie et ses heures quand elle les dit, sous le code et le libelle de sa rubrique
    /// (`calcul::ligne_rattachee`). Une ligne qui n'est pas rattachee garde ce qu'elle imprime
    /// (`PaieImportee::remuneration`) : elle n'est pas une ligne de paie.
    pub(crate) fn rattachee(&self, ctx: &Contexte) -> R<Option<crate::calcul::LigneRattachee>> {
        let (Some(rubrique), Some(montant)) = (&self.rubrique, self.montant) else { return Ok(None) };
        crate::calcul::ligne_rattachee(rubrique, self.paiement, self.heures, self.heures_imprimees, montant, ctx).map(Some)
    }
}

/// UNE LIGNE DE COTISATION QU'UN BULLETIN IMPRIME ; `cotisation` : celle du bareme que l'import lui a donnee (`None` : il
/// ne l'a pas qualifiee) ; ce que le bulletin n'imprime pas est vide. Un etat la lit d'une paie du mois importee
/// (`etats::CotisationDuMois`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CotisationImprimee {
    pub famille: Option<droit::forme_bareme::FamilleDeCotisation>,
    pub libelle: String,
    pub cotisation: Option<droit::bulletins::RegroupementDeComparaison>,
    /// La base imprimee, dans la grandeur que sa cotisation compte, posee quand l'import la qualifie
    /// (`calcul::BaseDeCotisation::imprimee`) : des euros, ou des heures pour la deduction des heures supplementaires.
    pub base: Option<crate::calcul::BaseDeCotisation>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub taux_employeur: Option<Taux>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub montant_employeur: Option<Montant>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub taux_salarie: Option<Taux>,
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub montant_salarie: Option<Montant>,
    pub hors_total: bool,
}

/// Les bases du bloc 78 d'une paie versee, chacune en texte (`socle::grandeurs::ecrit::texte`), relue d'un nombre ou
/// d'un texte (`socle::grandeurs::lu::nombre_ou_texte`).
mod bases_en_texte {
    use droit::base_assujettie::BaseAssujettie;
    use serde::{Deserialize, Serialize};
    use socle::grandeurs::Montant;
    use std::collections::BTreeMap;

    #[derive(Serialize, Deserialize)]
    struct EnTexte(
        #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")] Montant,
    );

    pub fn serialize<S: serde::Serializer>(t: &BTreeMap<BaseAssujettie, Montant>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(t.iter().map(|(k, m)| (k, EnTexte(*m))))
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<BaseAssujettie, Montant>, D::Error> {
        BTreeMap::<BaseAssujettie, EnTexte>::deserialize(d).map(|t| t.into_iter().map(|(k, EnTexte(m))| (k, m)).collect())
    }
}

/// Le bulletin qui a complete la paie : sa copie, sa page, le logiciel qui l'a fait, son numero, le numero du contrat
/// qu'il imprime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulletinSource {
    pub fichier: NomDeFichier,
    pub page: u64,
    pub logiciel: Option<LogicielDUnBulletin>,
    pub numero: Option<String>,
    pub contrat: Option<NumeroContrat>,
}

/// CE QUI RECONNAIT UNE PAIE VERSEE d'une comparaison a l'autre, la seule chose que son empreinte signe
/// (`ecarts::empreinte`) : la liste fixe de ce que les pieces en disaient quand l'empreinte est nee, ecrite comme elle
/// l'etait, sans la date de l'import (ecrite `null`). Un champ que l'import ajoute ensuite a la paie, ou a ses lignes,
/// n'y entre jamais : une paie rangee avant garde son empreinte quand une reimportation la complete. La paie s'y
/// decompose champ par champ : un champ neuf de la paie doit y etre ecarte par son nom.
#[derive(Serialize)]
pub struct GraineDUnePaie {
    contrat: CleDePaieVersee,
    nir: Option<droit::fiche::Nir>,
    numero_objet: Option<NumeroObjetSpectacle>,
    periode: Option<socle::date::PeriodeOuverte>,
    quotite: Option<droit::natures::QuotiteDuContrat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    motif_recours: Option<droit::natures::MotifDeRecours>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nature: Option<NatureDeContrat>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    brut: Option<Montant>,
    nets: GraineDesNets,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_a_payer: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_avant_impot: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_social: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    cotisations_salariales: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    cotisations_patronales: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    cout_employeur: Option<Montant>,
    verse_le: Option<Jour>,
    depose_le: Option<Jour>,
    fichier: Option<NomDeFichier>,
    #[serde(serialize_with = "bases_en_texte::serialize")]
    bases: BTreeMap<BaseAssujettie, Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    heures: Option<Heures>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    duree_du_travail: Option<Heures>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    cachets: Option<Cachets>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    jours: Option<Jours>,
    spectacle: Option<String>,
    analytique: Option<String>,
    lignes: Vec<GraineDUneLigne>,
    dates: Vec<socle::date::Periode>,
    cotisations: Option<Vec<GraineDUneCotisation>>,
    emploi_imprime: Option<droit::emplois::EmploiEngagement>,
    bulletin: Option<GraineDuBulletin>,
    /// La date de l'import ne reconnait pas la paie : la graine l'ecrit `null`, toujours.
    importe_le: (),
}

/// Les nets d'une paie, dans sa graine (`GraineDUnePaie`).
#[derive(Serialize)]
struct GraineDesNets {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_imposable: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    net_verse: Option<Montant>,
    taux_pas: Option<droit::pas::TauxDePas>,
    type_pas: Option<droit::type_taux_pas::TypeDeTauxPas>,
    identifiant_pas: Option<droit::pas::IdentifiantDuTauxPas>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pas: Option<Montant>,
}

/// Une ligne de remuneration, dans la graine de sa paie (`GraineDUnePaie`) : sans les heures qu'elle imprime, que
/// l'import lui a ajoutees ensuite.
#[derive(Serialize)]
struct GraineDUneLigne {
    libelle: String,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    montant: Option<Montant>,
    soumis: bool,
    rubrique: Option<droit::catalogue::CodeDeRubrique>,
    paiement: Option<crate::ligne::PaiementDeLigne>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    heures: Option<socle::grandeurs::HeuresParUnite>,
}

/// Une ligne de cotisation, dans la graine de sa paie (`GraineDUnePaie`).
#[derive(Serialize)]
struct GraineDUneCotisation {
    famille: Option<droit::forme_bareme::FamilleDeCotisation>,
    libelle: String,
    cotisation: Option<droit::bulletins::RegroupementDeComparaison>,
    base: Option<crate::calcul::BaseDeCotisation>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    taux_employeur: Option<Taux>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    montant_employeur: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    taux_salarie: Option<Taux>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    montant_salarie: Option<Montant>,
    hors_total: bool,
}

/// Le bulletin d'une paie, dans sa graine (`GraineDUnePaie`).
#[derive(Serialize)]
struct GraineDuBulletin {
    fichier: NomDeFichier,
    page: u64,
    logiciel: Option<LogicielDUnBulletin>,
    numero: Option<String>,
    contrat: Option<NumeroContrat>,
}

impl PaieVersee {
    /// L'ETABLISSEMENT DE LA PAIE, dans la fiche Employeur `fiche` du mois : celui que sa DSN declare quand la fiche le
    /// porte parmi ses autres etablissements (`ChampsEntreprise::etablissement`) ; sinon le siege (`None`). Un NIC que la
    /// fiche ne porte pas est celui du siege avant un changement de NIC (un demenagement), que la fiche n'a pas date.
    /// La paie compte donc au siege : rien de ce qu'elle a verse ne
    /// disparait des montants de l'annee ; l'apercu de l'import nomme l'etablissement que la fiche ne porte pas.
    pub fn etablissement_dans(&self, fiche: &droit::fiche::ChampsEntreprise) -> Option<droit::fiche::Nic> {
        self.etablissement.as_ref().filter(|n| fiche.etablissement(n).is_some()).cloned()
    }

    /// SA GRAINE (`GraineDUnePaie`) : ce qui la reconnait, champ par champ ; ce que l'import lui ajoute ensuite
    /// (`abattement`, les heures que ses lignes impriment, l'`etablissement` et l'`emploi_declare` de sa DSN, qu'une paie
    /// rangee avant ne porte pas) et la date de l'import en sont ecartes.
    pub fn graine(&self) -> GraineDUnePaie {
        let PaieVersee {
            contrat,
            nir,
            numero_objet,
            periode,
            quotite,
            motif_recours,
            nature,
            brut,
            nets: Nets { net_imposable, net_verse, taux_pas, type_pas, identifiant_pas, pas },
            net_a_payer,
            net_avant_impot,
            net_social,
            cotisations_salariales,
            cotisations_patronales,
            cout_employeur,
            verse_le,
            depose_le,
            fichier,
            etablissement: _,
            bases,
            assiette_taxe_apprentissage: _,
            brut_dit: _,
            base_csg_dite: _,
            base_cotisations_dite: _,
            activite_du_bulletin: _,
            heures,
            duree_du_travail,
            abattement: _,
            cachets,
            jours,
            spectacle,
            analytique,
            lignes,
            dates,
            cotisations,
            emploi_imprime,
            emploi_declare: _,
            bulletin,
            importe_le: _,
        } = self.clone();
        let ligne = |l: LigneImprimee| {
            let LigneImprimee { libelle, montant, soumis, rubrique, paiement, heures, heures_imprimees: _ } = l;
            GraineDUneLigne { libelle, montant, soumis, rubrique, paiement, heures }
        };
        let cotisation = |c: CotisationImprimee| {
            let CotisationImprimee { famille, libelle, cotisation, base, taux_employeur, montant_employeur, taux_salarie, montant_salarie, hors_total } = c;
            GraineDUneCotisation { famille, libelle, cotisation, base, taux_employeur, montant_employeur, taux_salarie, montant_salarie, hors_total }
        };
        GraineDUnePaie {
            contrat,
            nir,
            numero_objet,
            periode,
            quotite,
            motif_recours,
            nature,
            brut,
            nets: GraineDesNets { net_imposable, net_verse, taux_pas, type_pas, identifiant_pas, pas },
            net_a_payer,
            net_avant_impot,
            net_social,
            cotisations_salariales,
            cotisations_patronales,
            cout_employeur,
            verse_le,
            depose_le,
            fichier,
            bases,
            heures,
            duree_du_travail,
            cachets,
            jours,
            spectacle,
            analytique,
            lignes: lignes.into_iter().map(ligne).collect(),
            dates,
            cotisations: cotisations.map(|cs| cs.into_iter().map(cotisation).collect()),
            emploi_imprime,
            bulletin: bulletin.map(|BulletinSource { fichier, page, logiciel, numero, contrat }| GraineDuBulletin { fichier, page, logiciel, numero, contrat }),
            importe_le: (),
        }
    }
}

/// UN CONTRAT ATTESTE, AVEC LES BORNES DE SON ENGAGEMENT : la ligne que l'import manipule, de la lecture de la piece a
/// l'engagement ecrit (`Neuf`). `salarie` est la cle de la fiche : une ligne de l'apercu peut ne pas en avoir (`None`
/// tant qu'elle n'existe pas, ecrit `<a creer>`) ; une ligne relue d'un engagement importe en a toujours une
/// (`ContratRelu`). `numero`, le numero de contrat de l'engagement qui le porte. Elle se rend a la page telle qu'elle
/// s'ecrit (`Serialize`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(bound(serialize = "S: CleDeLaLigne"))]
pub struct ContratLu<S = Option<IdSalarie>> {
    #[serde(serialize_with = "ecrit_salarie")]
    pub salarie: S,
    /// Les dates du contrat, quand la ligne dit son debut (sans fin : il court encore).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periode: Option<PeriodeOuverte>,
    #[serde(rename = "contrat", skip_serializing_if = "Option::is_none")]
    pub numero: Option<crate::numeros::NumeroContrat>,
    #[serde(flatten)]
    pub contrat: ContratAtteste,
}

/// UNE PAIE VERSEE, AVEC SON MOIS ET LE SALARIE DE SON ENGAGEMENT : la ligne de paie que l'import manipule, de la
/// lecture de la DSN ou du bulletin a l'engagement ecrit. Sa cle de salarie, comme celle de `ContratLu` : facultative
/// dans l'apercu, toujours la (`PaieRelue`) dans une ligne relue d'un engagement importe.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(bound(serialize = "S: CleDeLaLigne"))]
pub struct PaieLue<S = Option<IdSalarie>> {
    pub mois: Mois,
    #[serde(serialize_with = "ecrit_salarie")]
    pub salarie: S,
    #[serde(flatten)]
    pub paie: PaieVersee,
}

/// Le contrat atteste relu d'un engagement importe : son salarie a sa fiche.
pub type ContratRelu = ContratLu<IdSalarie>;

/// Une paie versee relue d'un engagement importe : son salarie a sa fiche.
pub type PaieRelue = PaieLue<IdSalarie>;

/// LA CLE DU SALARIE D'UNE LIGNE LUE, telle que la page la lit : celle de sa fiche, ou `<a creer>` tant que sa fiche
/// n'existe pas (`None`, dans l'apercu).
pub trait CleDeLaLigne {
    fn ecrite(&self) -> &str;
}

impl CleDeLaLigne for IdSalarie {
    fn ecrite(&self) -> &str {
        self.as_str()
    }
}

impl CleDeLaLigne for Option<IdSalarie> {
    fn ecrite(&self) -> &str {
        match self {
            Some(c) => c.as_str(),
            None => "<a creer>",
        }
    }
}

pub fn ecrit_salarie<C:CleDeLaLigne, S: serde::Serializer>(salarie: &C, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(salarie.ecrite())
}

impl ContratRelu {
    /// La meme ligne, parmi celles de l'apercu.
    pub fn a_l_apercu(self) -> ContratLu {
        ContratLu { salarie: Some(self.salarie), periode: self.periode, numero: self.numero, contrat: self.contrat }
    }
}

impl PaieRelue {
    /// La meme ligne, parmi celles de l'apercu.
    pub fn a_l_apercu(self) -> PaieLue {
        PaieLue { mois: self.mois, salarie: Some(self.salarie), paie: self.paie }
    }
}

impl<S: Clone> PaieLue<S> {
    /// Ce qui la reconnait d'un import a l'autre : (mois, salarie, contrat).
    pub fn cle(&self) -> (Mois, S, CleDePaieVersee) {
        (self.mois, self.salarie.clone(), self.paie.contrat.clone())
    }

    /// La meme, sans ce qui dit quand elle a ete importee : deux lectures des memes pieces se comparent ainsi.
    pub fn sans_date_d_import(&self) -> PaieLue<S> {
        let mut p = self.clone();
        p.paie.importe_le = None;
        p
    }
}

impl PaieVersee {
    /// SON SALAIRE BRUT : celui que ses pieces disent, qui fait foi ; sinon celui que la compagnie a dit (`brut_dit`) ;
    /// vide quand personne ne le dit.
    pub fn brut_lu(&self) -> Option<Montant> {
        self.brut.or(self.brut_dit)
    }

    /// SON ACTIVITE : celle de la piece qui la declare, ou, mesure par mesure, celle du bulletin que la compagnie a retenu a
    /// sa place (`ActiviteDuBulletin`).
    pub fn activite_lue(&self) -> ActiviteDuMois {
        let declaree = ActiviteDuMois { cachets: self.cachets, heures: self.heures, jours: self.jours };
        match self.activite_du_bulletin {
            Some(b) if b.retenue => ActiviteDuMois { cachets: b.cachets.or(declaree.cachets), heures: b.heures.or(declaree.heures), jours: b.jours.or(declaree.jours) },
            _ => declaree,
        }
    }

    /// L'assiette de la CSG que ses pieces disent (`base_csg`), sinon celle que la compagnie a dite.
    pub fn base_csg_lue(&self) -> R<Option<Montant>> {
        Ok(self.base_csg()?.or(self.base_csg_dite))
    }

    /// La base 03 (brute deplafonnee) que sa DSN deposee declare (bloc 78), sinon celle que la compagnie a dite.
    pub fn base_cotisations_lue(&self) -> Option<Montant> {
        self.base_cotisations_declaree().or(self.base_cotisations_dite)
    }

    fn base_cotisations_declaree(&self) -> Option<Montant> {
        self.bases.get(&BaseAssujettie::BruteDeplafonnee).copied()
    }

    /// SON ASSIETTE DE LA CSG, comme sa paie rangee la range (`Importe::paie`, ou « le bulletin passe devant la DSN ») :
    /// la base que son bulletin imprime sur la ligne de la CSG (`CSG_DED`, puis `CSG_CRDS_ND`, les lignes du bareme sur
    /// l'assiette de la CSG), sinon celle que sa DSN deposee declare (bloc 78, code 04). Vide : ni l'un ni l'autre ne la
    /// dit.
    fn base_csg(&self) -> R<Option<Montant>> {
        use droit::forme_bareme::{CSG_CRDS_ND, CSG_DED};
        let imprimee = |id: &droit::forme_bareme::IdDeCotisation| {
            self.cotisations.iter().flatten().filter(|l| l.cotisation == Some(droit::bulletins::RegroupementDeComparaison::Cotisation(id.clone()))).find_map(|l| l.base.filter(|b| !b.est_nulle()))
        };
        match imprimee(&CSG_DED).or_else(|| imprimee(&CSG_CRDS_ND)) {
            Some(b) => Ok(Some(b.en_euros(Assiette::Csg)?)),
            None => Ok(self.bases.get(&BaseAssujettie::Csg).copied()),
        }
    }

    /// Une paie dont on ne sait encore que ce qui la reconnait et la declare.
    pub fn vide(contrat: CleDePaieVersee) -> PaieVersee {
        PaieVersee {
            contrat,
            nir: None,
            numero_objet: None,
            periode: None,
            quotite: None,
            motif_recours: None,
            nature: None,
            brut: None,
            nets: Nets::default(),
            net_a_payer: None,
            net_avant_impot: None,
            net_social: None,
            cotisations_salariales: None,
            cotisations_patronales: None,
            cout_employeur: None,
            verse_le: None,
            depose_le: None,
            fichier: None,
            etablissement: None,
            bases: BTreeMap::new(),
            assiette_taxe_apprentissage: None,
            brut_dit: None,
            base_csg_dite: None,
            base_cotisations_dite: None,
            activite_du_bulletin: None,
            heures: None,
            duree_du_travail: None,
            abattement: None,
            cachets: None,
            jours: None,
            spectacle: None,
            analytique: None,
            lignes: Vec::new(),
            dates: Vec::new(),
            cotisations: None,
            emploi_imprime: None,
            emploi_declare: None,
            bulletin: None,
            importe_le: None,
        }
    }
}

/// CE QU'UN BULLETIN COMPTE AUTREMENT QUE LA DSN DE LA MEME PAIE : les seules mesures qui different (une mesure vide est la
/// meme des deux cotes), et si la compagnie les retient. La DSN est retenue tant qu'elle n'a pas choisi : c'est ce qui est
/// declare (`activite_du_mois`). Les mesures de la DSN restent dans la paie, telles qu'elle les declare : le choix se
/// reprend.
///
/// Ce qu'un bulletin compte autrement que la DSN de la même paie, et si la compagnie le retient ; la DSN reste à côté.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiviteDuBulletin {
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub cachets: Option<Cachets>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub heures: Option<Heures>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    pub jours: Option<Jours>,
    pub retenue: bool,
}

impl ActiviteDuBulletin {
    /// CE QUE LE BULLETIN COMPTE (`du_bulletin`) AUTREMENT QUE LA DSN QUI DECLARE LA PAIE `p` ; `None` : les deux comptent
    /// pareil, ou aucune DSN ne la declare. Le choix de la compagnie (`retenue`) ne vaut que tant qu'ils different.
    pub fn qui_differe(p: &PaieVersee, du_bulletin: ActiviteDuMois, retenue: bool) -> Option<ActiviteDuBulletin> {
        let b = ActiviteDuBulletin {
            cachets: du_bulletin.cachets.filter(|n| p.cachets.is_some_and(|a| a != *n)),
            heures: du_bulletin.heures.filter(|n| p.heures.is_some_and(|a| heures_differentes(a, *n))),
            jours: du_bulletin.jours.filter(|n| p.jours.is_some_and(|a| a != *n)),
            retenue,
        };
        (!p.contrat.d_un_bulletin() && !b.mesures().est_muette()).then_some(b)
    }

    /// Ses mesures, sans le choix.
    pub fn mesures(&self) -> ActiviteDuMois {
        ActiviteDuMois { cachets: self.cachets, heures: self.heures, jours: self.jours }
    }
}

/// Les heures `paie` d'une paie et celles, `bulletin`, de son bulletin different-elles ? Une paie qui se declare a l'heure
/// (152) face aux heures exactes du bulletin (151,67) dit les memes ; sinon, exactes.
pub fn heures_differentes(paie: Heures, bulletin: Heures) -> bool {
    let arrondie = socle::grandeurs::entiere(paie).is_some() && socle::grandeurs::entiere(bulletin).is_none();
    if arrondie { !paie.a_moins_d_une_heure(bulletin) } else { paie != bulletin }
}

/// L'ACTIVITE D'UN MOIS REPRIS (`activite_du_mois`) : ses cachets, ses heures et ses jours de travail remunere, chacun
/// vide quand les pieces le taisent (vide n'est pas zero). Des cachets entiers ; des heures et des jours tels que les
/// pieces les disent (la DSN : `151.67`), en texte. Chacun sans zero inutile (`3.00` de la DSN : `3`), comme ceux d'une
/// paie calculee : une valeur, une ecriture.
///
/// Activité d'un mois repris : ses cachets, heures et jours de travail rémunéré, chacun vide quand les pièces le
/// taisent ; une seule règle, `importe::activite_du_mois`, que lisent la carte du mois importé, la comparaison, la
/// CASC-SVP et les états par `PaieDuMois::activite`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct ActiviteDuMois {
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub cachets: Option<Cachets>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub heures: Option<Heures>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub jours: Option<Jours>,
}

impl ActiviteDuMois {
    /// N'en dit-elle rien ?
    pub fn est_muette(&self) -> bool {
        self.cachets.is_none() && self.heures.is_none() && self.jours.is_none()
    }

    /// Celle qui n'est pas nulle : une mesure nulle (`0.00`) ne remplit aucune case.
    pub fn non_nulle(self) -> ActiviteDuMois {
        ActiviteDuMois { cachets: self.cachets.filter(|n| !n.est_nul()), heures: self.heures.filter(|n| !n.est_nul()), jours: self.jours.filter(|n| !n.est_nul()) }
    }
}

/// L'ACTIVITE QUE LES PIECES DISENT D'UN CONTRAT REPRIS POUR `mois` (`ActiviteDuMois`), chacune vide quand elles la
/// taisent. Une seule regle, pour ce qui lit l'activite d'un mois repris :
/// - ce que la DSN declare pour le mois (`PaieVersee::heures`, `cachets`, `jours`) : quand deux pieces disent le meme
///   contrat, la DSN vaut (Léandre, 19/11/2026 : « ce qu'on déclare, c'est ce qui est valable pour France Travail ») ;
///   la piece du contrat n'y ajoute que ce qu'elle tait. La DSN valorise l'activite « par periode de paie »
///   (`bloc-S21.G00.53.txt`) ; ce que la compagnie prend au bulletin a sa place (`ActiviteDuBulletin::retenue`) l'emporte ;
/// - sans DSN, le contrat qu'une AEM, un bulletin ou un certificat atteste (`contrat`), quand il tient dans `mois` et en
///   dit quelque chose : la piece du contrat compte le contrat entier, qui est ici celui du mois ;
/// - sinon, le bulletin du mois (`paie`). Un contrat qui deborde du mois ne dit pas ce qui est de ce mois : la paie le
///   dit.
///
/// `debut` et `fin` : les bornes de l'engagement qui porte le contrat (`Importe::activite_du_mois` les lit sur lui).
pub fn activite_du_mois(
    mois: Mois, paie: Option<&PaieVersee>, contrat: Option<&ContratAtteste>, debut: Option<Jour>, fin: Option<Jour>,
) -> ActiviteDuMois {
    let tient = [debut, fin].iter().all(|j| j.is_some_and(|j| j.mois_civil() == mois));
    let atteste = contrat.filter(|_| tient).map(|c| ActiviteDuMois { cachets: c.cachets, heures: c.heures, jours: c.jours }).filter(|a| !a.est_muette());
    let a = match (paie.map(|p| (p, p.activite_lue())), atteste) {
        (Some((p, lue)), Some(a)) if !p.contrat.d_un_bulletin() => ActiviteDuMois { cachets: lue.cachets.or(a.cachets), heures: lue.heures.or(a.heures), jours: lue.jours.or(a.jours) },
        (_, Some(a)) => a,
        (Some((_, lue)), None) => lue,
        (None, None) => ActiviteDuMois::default(),
    };
    ActiviteDuMois { cachets: a.cachets.map(sans_zero), heures: a.heures.map(sans_zero), jours: a.jours.map(sans_zero) }
}

/// DEUX CONTRATS, QUELLES QUE SOIENT LEURS DATES : deux pieces du meme salarie qui disent chacune un numero d'objet, et
/// pas le meme, ou chacune une nature, et pas la meme. Le numero d'objet (S21.G00.40.050, « attribue par le CNCS pour
/// chaque spectacle ou chaque production ») et la nature (S21.G00.40.007) sont des rubriques du bloc Contrat, une valeur
/// par contrat (`atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`) : deux valeurs differentes, deux contrats, meme
/// quand leurs dates se chevauchent (deux spectacles la meme semaine). Une piece qui ne dit pas l'un ou l'autre (un
/// certificat Congés Spectacles n'imprime pas le numero d'objet, le bulletin d'un permanent pas sa nature) ne contredit
/// rien sur ce point. La seule regle, que lisent le registre des contrats attestes (`import::attestes`) et ce qui
/// rapproche deux pieces du meme contrat (`routes::importation::ecrite::meme_contrat`).
pub fn deux_contrats(
    objet: Option<&NumeroObjetSpectacle>,
    nature: Option<NatureDeContrat>,
    autre_objet: Option<&NumeroObjetSpectacle>,
    autre_nature: Option<NatureDeContrat>,
) -> bool {
    matches!((objet, autre_objet), (Some(a), Some(b)) if !a.meme(b)) || matches!((nature, autre_nature), (Some(a), Some(b)) if a != b)
}

impl ContratAtteste {
    /// Un contrat dont on ne sait encore que ce qui l'atteste, et la nature que la piece atteste (`None` : a dire).
    pub fn vide(atteste_par: Attestation, nature: Option<NatureDeContrat>) -> ContratAtteste {
        ContratAtteste {
            atteste_par,
            numero_objet: None,
            heures: None,
            cachets: None,
            jours: None,
            heures_enseignement: None,
            brut: None,
            base_conge: None,
            nature,
            numero_bulletin: None,
            numero_contrat: None,
            numero_attestation: None,
            numero_certificat: None,
            atteste_le: None,
            fichier: None,
            page: None,
            importe_le: None,
        }
    }
}

/// LA NATURE D'UN ENGAGEMENT IMPORTE, sur sa carte et ses pieces : celle qui a ete dite (la carte), sinon le contrat
/// d'usage que la derniere DSN deposee qui declare une de ses paies declare (`PaieVersee::nature` : la DSN vaut), sinon
/// celle que la piece du contrat atteste ; `None` : elle reste a dire. La seule regle, que lisent `Importe::nature` et ce
/// qui ecrit la nature dite (`routes::importation::nature`).
pub fn nature_de(carte: &Carte, pieces: &Pieces) -> Option<NatureDeContrat> {
    carte.nature.or_else(|| pieces.paies.values().rev().find_map(|p| p.nature)).or_else(|| pieces.contrat.as_ref().and_then(|c| c.nature))
}

/// LE MOTIF DE RECOURS D'UN CONTRAT REPRIS : celui que l'engagement dit, sinon celui que la derniere DSN deposee qui
/// declare une de ses paies declare pour lui (S21.G00.40.021, `PaieVersee::motif_recours`). `None` : personne ne le dit.
pub fn motif_de(carte: &Carte, pieces: &Pieces) -> Option<droit::natures::MotifDeRecours> {
    carte.motif_recours.or_else(|| pieces.paies.values().rev().find_map(|p| p.motif_recours))
}

/// LE MOTIF D'UN CDD REPRIS RESTE-T-IL A DIRE ? Sa nature est dite (`nature_de`), elle exige un motif de recours sans le
/// fixer (le CDD : SIG-11 de S21.G00.40.021, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` ;
/// `Nature::motif_recours_exige`), et personne ne le dit (`motif_de`). Il se dit dans la ligne de sa nature de l'ecran de
/// l'import (`OU_DIRE_LE_CONTRAT`), comme une nature a dire.
pub fn motif_a_dire(carte: &Carte, pieces: &Pieces) -> R<bool> {
    let Some(n) = nature_de(carte, pieces) else { return Ok(false) };
    let nat = n.proprietes()?;
    Ok(nat.motif_recours_exige() && nat.motif_recours_fixe().is_none() && motif_de(carte, pieces).is_none())
}

// ------------------------------------------------------------------ l'engagement importe

/// Un engagement importe : l'engagement tel qu'il est ecrit, ses pieces avec lui.
#[derive(Debug, Clone)]
pub struct Importe {
    objet: Objet,
}

impl Importe {
    /// L'engagement `o` s'il est importe. Rien ne s'y lit encore : une nature que le moteur ne connait pas se refuse a
    /// qui la lit (`permanent`), sur cet engagement seul.
    pub fn de(o: Objet) -> Option<Importe> {
        o.est_importe().then_some(Importe { objet: o })
    }

    /// L'engagement tel qu'il est ecrit.
    pub fn objet(&self) -> &Objet {
        &self.objet
    }

    /// Ce que l'import a lu de lui.
    pub fn pieces(&self) -> &Pieces {
        self.objet.pieces().expect("un engagement importé a ses pièces (`de`)")
    }

    /// La carte de l'engagement lui-meme (son salarie, ses bornes, son numero, sa nature).
    fn carte(&self) -> &Carte {
        self.objet.carte()
    }

    /// Quand il a ete importe.
    pub fn le(&self) -> Jour {
        self.pieces().le
    }

    /// Ce que l'AEM, le bulletin ou le certificat atteste du contrat, s'il l'est.
    pub fn contrat(&self) -> Option<&ContratAtteste> {
        self.pieces().contrat.as_ref()
    }

    /// Ce qui a ete verse, mois par mois.
    pub fn paies(&self) -> &BTreeMap<Mois, PaieVersee> {
        &self.pieces().paies
    }

    /// Le spectacle de la paie `p` (`spectacle_de_la_paie`, avec le contrat que l'engagement atteste).
    pub fn spectacle_de(&self, ctx: &Contexte, p: &PaieVersee) -> R<Option<droit::contexte::IdSpectacle>> {
        spectacle_de_la_paie(ctx, Some(p), self.contrat())
    }

    /// LE CONTRAT D'UN PERMANENT S'ATTESTE MOIS PAR MOIS (`permanent`), comme ses bulletins l'ont atteste, et celui que
    /// ses seules DSN declarent : chaque mois verse, avec ses dates dans le contrat (celui de l'engagement :
    /// `Carte::contrat`) et la paie de ce mois. `None` : un mois verse que les dates du contrat ne touchent pas -- il se
    /// lit, et chaque lecteur dit ce qu'il en fait. Vide : l'engagement ne dit pas son debut. Le seul chemin, que lisent
    /// le registre de l'import et le calendrier des mois passes.
    pub fn mois_par_mois(&self) -> R<Vec<(Mois, Option<socle::date::Periode>, &PaieVersee)>> {
        let Some(contrat) = self.carte().contrat()? else { return Ok(Vec::new()) };
        Ok(self.paies().iter().map(|(m, p)| (*m, contrat.croise(&socle::date::Periode::du_mois(*m)), p)).collect())
    }

    /// La nature du contrat : celle qui a ete dite (l'engagement), sinon celle que la piece atteste
    /// (`routes::importation::bulletins` : une AEM, un certificat Congés Spectacles, un bulletin qui porte une marque du
    /// spectacle), sinon le contrat d'usage que sa DSN declare (`PaieVersee::nature`). `None` : elle reste a dire
    /// (`a_dire`).
    pub fn nature(&self) -> Option<NatureDeContrat> {
        self.nature_dite()
    }

    /// LA NATURE SOUS LAQUELLE CE QUI A ETE VERSE SE RANGE (`paie`) : la sienne (`nature`). Une nature ne se devine pas
    /// (regle 6) : tant qu'elle reste a dire, le refus la nomme, et elle se dit par `importation-nature`.
    pub fn nature_rangee(&self) -> R<NatureDeContrat> {
        self.nature().ok_or_else(|| {
            socle::echec::cle(
                socle::mots!(
                    "{} (rang {}) : la nature de ce contrat repris reste à dire ({}) ; \
                     ce qu'il a versé ne se range pas sans elle.",
                    self.objet.place.fichier, self.objet.place.rang, droit::page!(Import)
                ),
                "nature",
            )
        })
    }

    /// LES DATES DU CONTRAT QUE PAIE `p`, l'une de ses paies : celles de l'engagement, sinon celles de la paie. Le contrat
    /// d'un permanent finit a sa fin, dite ou declaree, jamais a celle du mois que paie un bulletin ; sans fin dite, un
    /// autre finit avec la paie. `None` : ni l'engagement ni la paie ne disent son debut. Sa paie dans les mots du moteur
    /// (`paie`) et la saisie que la comparaison refait (`ecarts`) le lisent.
    pub(crate) fn contrat_de_la_paie(&self, p: &PaieVersee) -> R<Option<PeriodeOuverte>> {
        let permanent = self.permanent()?;
        Ok(Some(match (self.carte().contrat()?, p.periode) {
            (Some(c), _) if c.fin().is_some() || permanent => c,
            (Some(c), paie) => match paie.and_then(|o| o.fin()) {
                Some(fin) => c.fermee_au(fin)?.into(),
                None => c,
            },
            (None, Some(o)) if permanent => o.sans_fin(),
            (None, Some(o)) => o,
            (None, None) => return Ok(None),
        }))
    }

    /// LE MOTIF DE RECOURS DU CONTRAT : celui que l'engagement dit, sinon celui que la derniere DSN deposee qui declare
    /// une de ses paies declare pour lui (S21.G00.40.021, `PaieVersee::motif_recours`) : une piece propre se prend telle
    /// quelle (regle 1). `None` : personne ne le dit.
    pub fn motif_recours(&self) -> Option<droit::natures::MotifDeRecours> {
        motif_de(self.carte(), self.pieces())
    }

    /// Le motif de son CDD reste-t-il a dire (`motif_a_dire`) ?
    pub fn motif_a_dire(&self) -> R<bool> {
        motif_a_dire(self.carte(), self.pieces())
    }

    /// L'activite que ses pieces disent pour `mois` (`activite_du_mois`, aux bornes de l'engagement). UN PERMANENT N'A PAS
    /// DE JOURS TRAVAILLES SUR SES PIECES : sa DSN ne declare que ses heures (S21.G00.53, unite 10 :
    /// `atelier/reference/sources/suspension-non-remuneree/net-entreprises-fiche2640-volumes-activite-s21g00-53-20260929.txt`), et les « Jours » que
    /// son bulletin imprime comptent le calendrier (« Jours 31,00 » en decembre, cumul 365 sur l'annee : bulletins de
    /// l'Hotel de Bourgogne, ticket #769), non les jours travailles qu'une paie faite ici compte ; ils restent vides.
    pub fn activite_du_mois(&self, mois: Mois) -> R<ActiviteDuMois> {
        let a = activite_du_mois(mois, self.paies().get(&mois), self.contrat(), self.carte().debut, self.carte().fin);
        Ok(match self.permanent()? {
            true => ActiviteDuMois { jours: None, ..a },
            false => a,
        })
    }

    /// LES CHIFFRES DE SA PAIE `p` DE `mois`, tels que ses pieces et la compagnie les disent (`etats::ChiffresDUneReprise`) : le
    /// brut (`brut_lu`), l'assiette de la CSG (`base_csg_lue`), la base 03 (`base_cotisations_lue`), ce qui cotise
    /// (`cotisee`), l'assiette de sa taxe d'apprentissage (bloc 81). Ce que les pieces et la compagnie taisent est vide. Les
    /// memes, que la paie soit rangee ou mise de cote.
    pub fn chiffres(&self, ctx: &Contexte, mois: Mois, p: &PaieVersee) -> R<crate::etats::ChiffresDUneReprise> {
        Ok(crate::etats::ChiffresDUneReprise {
            brut: p.brut_lu(),
            cotisee: match (p.base_cotisations_lue(), p.abattement) {
                (Some(base), _) => Some(base),
                (None, None) => p.brut_lu(),
                // Un bareme qui ne va pas jusqu'a cette paie ne ferme qu'elle : ce qui cotise reste a dire.
                (None, Some(_)) => socle::echec::de_cote(self.brut_abattu(ctx, mois, p))?.flatten(),
            },
            base_csg: p.base_csg_lue()?,
            base_brute_deplafonnee: p.base_cotisations_lue(),
            assiette_taxe_apprentissage: p.assiette_taxe_apprentissage,
        })
    }

    /// LE BRUT ABATTU DE SA PAIE `p` DE `mois`, de la deduction forfaitaire specifique que son bulletin imprime
    /// (`PaieVersee::abattement`), quand rien ne dit la base de ses cotisations : le meme calcul qu'une paie d'ici
    /// (`calcul::deduction::retenue`, arrete du 4 septembre 2025, art. 9), avec la limite de l'annee, compte tenu de ce que les
    /// paies reprises du salarie ont deja deduit avant elle dans l'annee (une base declaree plus basse que son brut le dit
    /// aussi), et le SMIC de ses heures pour minimum. `None` : elle n'imprime pas d'abattement, ou il manque son brut ou les
    /// heures d'une de ces paies.
    pub fn brut_abattu(&self, ctx: &Contexte, mois: Mois, p: &PaieVersee) -> R<Option<Montant>> {
        if p.abattement.is_none() || p.brut_lu().is_none() {
            return Ok(None);
        }
        let importes = tous(&ctx.lu)?;
        let du_salarie = importes.iter().filter(|i| i.objet().carte().salarie == self.objet().carte().salarie);
        let mut de_l_annee: Vec<(Mois, &Importe, &PaieVersee)> =
            du_salarie.flat_map(|i| i.paies().iter().map(move |(m, p)| (*m, i, p))).filter(|(m, ..)| m.annee() == mois.annee() && *m <= mois).collect();
        de_l_annee.sort_by_key(|(m, ..)| *m);
        let mut deja = Montant::ZERO;
        for (m, i, x) in de_l_annee {
            let Some(brut) = x.brut_lu() else { continue };
            let deduite = match (x.base_cotisations_lue(), x.abattement) {
                (Some(base), _) => (brut - base).max(Montant::ZERO),
                (None, Some(taux)) => match i.deduction(ctx, m, x, brut, taux, deja)? {
                    Some(d) => d,
                    None => return Ok(None),
                },
                (None, None) => continue,
            };
            if m == mois && x.contrat == p.contrat {
                return Ok(Some(brut - deduite));
            }
            deja += deduite;
        }
        Ok(None)
    }

    /// Ce que sa paie `p` deduit au taux `taux` de son brut `brut`, l'annee ayant deja deduit `deja` : au plus ce qui reste
    /// de la limite de l'annee, sans descendre sous le SMIC de ses heures ; un cachet n'en a pas, comme dans une paie d'ici
    /// (`calcul::Entrees::heures_hors_cachets`). La limite se lit au socle livre : la compagnie n'a pas a dire son taux AT/MP
    /// pour qu'on lise ce qu'un autre logiciel a paye. `None` : elle ne dit ni heures ni cachets.
    fn deduction(&self, ctx: &Contexte, mois: Mois, p: &PaieVersee, brut: Montant, taux: socle::grandeurs::Taux, deja: Montant) -> R<Option<Montant>> {
        let jour = mois.dernier_jour();
        let limite = ctx.socle_au(&jour)??.deduction_forfaitaire.plafond_annuel.montant;
        let activite = self.activite_du_mois(mois)?;
        let heures = match (activite.heures, activite.cachets, p.duree_du_travail) {
            (Some(h), ..) => h,
            (None, Some(_), _) => Heures::ZERO,
            (None, None, Some(h)) => h,
            (None, None, None) => return Ok(None),
        };
        let minimum = (heures * ctx.smic(&jour)?).au_centime();
        Ok(Some(::calcul::deduction::retenue(taux, limite, brut, deja, minimum).retenue))
    }

    /// La nature dite (l'engagement) ou attestee (la piece), sinon le contrat d'usage que la derniere DSN deposee qui
    /// declare une de ses paies declare (`PaieVersee::nature`) ; `None` : rien ne la porte.
    fn nature_dite(&self) -> Option<NatureDeContrat> {
        nature_de(self.carte(), self.pieces())
    }

    /// Sa nature reste-t-elle a dire ? Le bulletin d'un permanent ne la porte pas (`ContratAtteste::nature`), et personne ne l'a
    /// dite.
    pub fn a_dire(&self) -> bool {
        self.nature().is_none()
    }

    /// Le contrat d'un permanent : paye au mois, ou de nature encore a dire. Refus : sa nature dite n'est pas une que le
    /// moteur connait (le refus reste sur cet engagement, a qui le lit).
    pub fn permanent(&self) -> R<bool> {
        match self.nature() {
            Some(n) => Ok(n.proprietes()?.mensuelle()),
            None => Ok(true),
        }
    }

    /// LE CONTRAT D'USAGE QUI CONTINUE ICI : le dernier mois verse par l'ancien logiciel, quand le contrat que la DSN
    /// deposee declare finit apres lui (S21.G00.40.010, sa fin previsionnelle : `norme-dsn/texte/bloc-S21.G00.40.txt`).
    /// Les mois qui suivent se paient ici, sous le numero et les dates que cette DSN lui a donnes (regle 4). Un contrat
    /// qu'une AEM atteste est fini (l'AEM se remet a la fin du contrat) ; un contrat paye au mois a sa propre reprise,
    /// sa nature dite (`import::nature`) ; sans numero, rien ne se reprend.
    pub fn continue_apres(&self) -> R<Option<Mois>> {
        let Some(&dernier) = self.paies().keys().max() else { return Ok(None) };
        let apres = self.carte().fin.is_some_and(|f| f.mois_civil() > dernier);
        let par_aem = self.contrat().is_some_and(|c| c.atteste_par == Attestation::Aem);
        // Le permanent ne se lit que s'il decide : un contrat fini avant, atteste par AEM ou sans numero ne continue pas.
        let continue_ = apres && !par_aem && self.carte().numero.is_some() && !self.permanent()?;
        Ok(continue_.then_some(dernier))
    }

    /// PEUT-IL TOUCHER `mois` ? Sans rien lire de sa nature : verse ce mois, ou entre son debut et sa fin (son debut, sans
    /// fin). Ce que `mois` rend est dans ces mois-la : qui cherche ceux d'un mois ne lit que les engagements qui le
    /// peuvent, et la nature illisible d'un autre ne le regarde pas.
    fn peut_toucher(&self, mois: Mois) -> bool {
        if self.paies().contains_key(&mois) {
            return true;
        }
        let Some(debut) = self.carte().debut.map(|j| j.mois_civil()) else { return false };
        match self.carte().fin {
            Some(fin) => debut <= mois && mois <= fin.mois_civil(),
            None => mois == debut,
        }
    }

    /// LE REFUS `e` DE CET ENGAGEMENT IMPORTE, qui le nomme (`stock::qui_de_l_objet`) : il ne se montre pas, les autres se
    /// lisent.
    pub fn refus(&self, lu: &LuDeLaCompagnie, e: socle::echec::Echec) -> socle::echec::Echec {
        let qui = stock::qui_de_l_objet(&self.objet, lu);
        e.reformuler(|p| format!("L'engagement importé de {} ne se montre pas : {}", qui, p))
    }

    /// Touche-t-il `mois` (`mois`) ? Seul celui qui le peut (`peut_toucher`) lit sa nature.
    pub fn touche(&self, mois: Mois) -> R<bool> {
        Ok(self.peut_toucher(mois) && self.mois()?.contains(&mois))
    }

    /// Les mois qu'il touche : de son debut a sa fin (au dernier mois verse, s'il continue ici : `continue_apres`), et
    /// ceux ou il a ete verse. Le contrat d'un permanent ne touche que les mois ou il a ete verse : des mois d'avant le
    /// premier bulletin repris, les pieces ne disent rien, et ceux d'apres le dernier sont ceux d'ici.
    pub fn mois(&self) -> R<Vec<Mois>> {
        let mut v: Vec<Mois> = self.paies().keys().copied().collect();
        if let Some(debut) = self.carte().debut.map(|j| j.mois_civil()).filter(|_| v.is_empty() || self.carte().fin.is_some()) {
            if !self.permanent()? {
                let fin = match (self.continue_apres()?, self.carte().fin.map(|j| j.mois_civil())) {
                    (Some(dernier), _) => dernier,
                    (None, Some(fin)) => fin,
                    (None, None) => debut,
                };
                v.extend(debut.jusqu_a(fin));
            }
        }
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// Le contrat atteste, avec les bornes de l'engagement. La nature dite est celle du contrat : il n'attend plus rien.
    pub fn contrat_lu(&self) -> R<Option<ContratRelu>> {
        let Some(contrat) = self.contrat() else { return Ok(None) };
        let mut contrat = contrat.clone();
        if let Some(n) = self.nature_dite() {
            contrat.nature = Some(n);
        }
        // Importe le jour ou il l'a ete la premiere fois ; sinon, le jour de l'import de ses pieces (`Pieces::le`).
        contrat.importe_le.get_or_insert(self.le());
        let numero = self.carte().numero.clone();
        Ok(Some(ContratLu { salarie: self.cle_ecrite()?, periode: self.carte().contrat()?, numero, contrat }))
    }

    /// Les paies versees, une par mois, avec le salarie de l'engagement.
    pub fn paies_lues(&self) -> R<Vec<PaieRelue>> {
        self.paies().iter().map(|(m, p)| self.paie_lue(*m, p)).collect()
    }

    fn paie_lue(&self, mois: Mois, p: &PaieVersee) -> R<PaieRelue> {
        let mut paie = p.clone();
        paie.importe_le.get_or_insert(self.le());
        Ok(PaieLue { mois, salarie: self.cle_ecrite()?, paie })
    }

    /// La cle de la fiche de son salarie, ecrite ; un engagement importe qui ne la dit pas se refuse.
    pub(crate) fn cle_ecrite(&self) -> R<droit::contexte::IdSalarie> {
        let o = &self.objet;
        o.carte().salarie.clone().ok_or_else(|| socle::refus!("l'engagement importé {} (rang {}) ne dit pas son salarié", o.place.fichier, o.place.rang))
    }
}

/// LA PILE DU BAREME D'UNE PAIE IMPORTEE (`calcul::bareme_pour_ranger`) : elle range ses bases, et dit l'organisme de
/// chacune de ses lignes (`encaissements`). `None` : le logiciel ne livre pas le bareme de son annee, ou la couche de sa
/// convention (`RienDeLivre`).
pub(crate) fn pile_de_la_paie_importee(ctx: &Contexte, engagement: &crate::Engagement, sal: &droit::fiche::SalarieDuContrat, nat: &droit::natures::Nature) -> R<Option<std::sync::Arc<droit::forme_bareme::Pile>>> {
    let fin_periode = engagement.periode_payee()?.fin();
    Ok(match ctx.de_quoi_calculer(&fin_periode)? {
        Ok(()) => {
            let caisse = droit::caisse_conges::affilie(nat, sal, &engagement.contrat())?;
            let majoree = droit::majoration_chomage::due(nat, engagement.motif_recours, &engagement.contrat())?;
            Some(crate::calcul::bareme_pour_ranger(ctx, sal, nat, &engagement.contrat(), &fin_periode, caisse, majoree)?)
        }
        Err(droit::contexte::RienDeLivre::Bareme(_) | droit::contexte::RienDeLivre::SansCouche { .. }) => None,
    })
}

/// LA PAIE D'UN ENGAGEMENT IMPORTE, DANS LES MOTS DU MOTEUR (`Importe::paie`) : ce que les pieces de l'ancien logiciel
/// disent de ce qui a ete verse, et rien de calcule. Un montant qu'elles taisent est vide (`None`) : non dit, jamais zero.
#[derive(Debug, Clone)]
pub struct PaieImportee {
    /// Le jour de l'import.
    pub le: Jour,
    pub engagement: crate::Engagement,
    pub salarie: droit::fiche::SalarieDuContrat,
    /// La fiche du spectacle dont le numero d'objet est celui que les pieces disent.
    pub spectacle: Option<droit::fiche::Spectacle>,
    /// Les lignes de remuneration que le bulletin imprime, dans son ordre (a defaut, le brut que la DSN declare), chacune
    /// avec sa ligne de remuneration quand l'import l'a rattachee (`LigneImprimee::rattachee`).
    pub remuneration: Vec<(LigneImprimee, Option<crate::calcul::LigneRattachee>)>,
    /// Les heures pour les annexes 8 et 10 (un cachet compte pour les heures que sa rubrique declare) : la somme de celles
    /// des lignes rattachees, sans zero inutile comme celles d'une paie calculee ; `None` : aucune ligne n'est rattachee.
    pub heures_annexes: Option<Heures>,
    /// Ses cachets, ses heures et ses jours du mois (`Importe::activite_du_mois`) ; une mesure que les pieces taisent
    /// est vide.
    pub activite: ActiviteDuMois,
    /// Les lignes de cotisation que le bulletin imprime, sous la cotisation que l'import leur a donnee, chaque taux dans
    /// sa forme la plus courte ; vide quand aucun bulletin ne les donne.
    pub lignes: Vec<CotisationImprimee>,
    /// Les bases que les pieces disent, la ou le bareme de la paie les range, chacune dans la grandeur qu'elles disent
    /// (`BaseDeCotisation::imprimee`, une base du bloc 78 en euros).
    pub bases: BTreeMap<Assiette, crate::calcul::BaseDeCotisation>,
    /// L'assiette de sa taxe d'apprentissage, que sa DSN deposee declare (`PaieVersee::assiette_taxe_apprentissage`) ;
    /// `None` : ses pieces ne la disent pas, et elle ne se devine pas (regle 1).
    pub assiette_taxe_apprentissage: Option<Montant>,
    pub brut: Option<Montant>,
    /// Le plafond applique : la base plafonnee que les pieces disent, quand elle est sous le brut.
    pub plafond: Option<Montant>,
    pub total_sal: Option<Montant>,
    pub total_pat: Option<Montant>,
    /// Le net avant impot : celui que le bulletin imprime, sinon le net paye ou verse plus l'impot preleve.
    pub net_a_payer: Option<Montant>,
    pub net_social: Option<Montant>,
    pub net_imposable: Option<Montant>,
    pub cout_employeur: Option<Montant>,
    pub numero_bulletin: Option<String>,
    /// Le prelevement a la source que les pieces disent ; `None` : elles n'en disent pas.
    pub pas: Option<PasImporte>,
    /// La pile du bareme de sa periode, celle qui a range ses bases (`pile_de_la_paie_importee`) : elle dit l'organisme
    /// de chacune de ses lignes (`encaissements`). `None` : le logiciel ne livre pas le bareme de son annee.
    pub pile: Option<std::sync::Arc<droit::forme_bareme::Pile>>,
}

/// Le prelevement a la source d'une paie importee : l'impot preleve, et le taux, son type et son identifiant que les
/// pieces disent (S21.G00.50.006 a .009). Elles ne disent ni l'abattement ni le montant soumis.
#[derive(Debug, Clone, PartialEq)]
pub struct PasImporte {
    pub taux: Option<droit::pas::TauxDePas>,
    pub type_taux: Option<droit::type_taux_pas::TypeDeTauxPas>,
    pub identifiant: Option<droit::pas::IdentifiantDuTauxPas>,
    pub prelevement: Montant,
}

impl Importe {
    /// LA PAIE DE `mois`, DANS LES MOTS DU MOTEUR (`PaieImportee`) : ce que les pieces de l'ancien logiciel disent de ce
    /// qui a ete verse, range comme le calcul range le sien, et rien de calcule. L'engagement porte l'identite importee
    /// (salarie, bornes, numero, nature : `nature_rangee`), le spectacle dont la fiche a son numero d'objet,
    /// l'emploi que le bulletin imprime, les lignes de remuneration lues et le jour du versement. Les lignes de
    /// cotisation sont celles du bulletin, sous la cotisation que l'import leur a donnee (`cotisation`).
    ///
    /// LES BASES se rangent ou le bareme de la paie les range : la base d'une ligne de cotisation du bulletin sous la
    /// base que le bareme donne a cette cotisation (`rubriques_bulletin`, `base`) ; une base que la DSN deposee declare
    /// (bloc 78, son code) sous celle que le bareme y declare (`cotisations_dsn`, `base78`), quand il n'en declare
    /// qu'une. Le bulletin passe devant la DSN, comme l'import le fait pour le brut et les nets.
    ///
    /// Ce que les pieces ne disent pas est vide.
    pub fn paie(&self, ctx: &Contexte, mois: Mois) -> R<PaieImportee> {
        let p = self.paies().get(&mois).ok_or_else(|| socle::refus!("{} (rang {}) : aucune paie importée en {}", self.objet.place.fichier, self.objet.place.rang, mois))?;
        let nature = self.nature_rangee()?;
        let nat = nature.proprietes()?;
        let ctx = ctx.du_mois(mois)?;
        let cle = self.carte().salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
        // Une paie importee : ce que l'ancien logiciel a declare, son metier par son code declare, son etablissement celui
        // que sa DSN declare (`PaieVersee::etablissement` ; vide, le siege, comme un engagement d'ici qui n'en dit pas).
        let mut sal = crate::calcul::convention_de_l_employeur(&ctx, droit::fiche::SalarieDuContrat::sans_carte(crate::fiche_du_salarie(&ctx, cle)?));
        sal.etablissement = p.etablissement_dans(&ctx.entreprise);
        // REGARDER N'EST JAMAIS REFUSE : un spectacle qu'aucune fiche ne porte encore manque a la paie (son spectacle reste
        // vide), il ne ferme pas la lecture du mois, et la carte du mois importe dit ce qui manque
        // (`import::mois::spectacle_de_la_carte`). Chaque refus de la regle dit un manque ; une panne qui en viendrait
        // remonte.
        let spectacle = match self.spectacle_de(&ctx, p) {
            Ok(s) => s,
            Err(e) if e.dit_un_manque() => None,
            Err(e) => return Err(e),
        };
        let spec = match &spectacle {
            Some(k) => Some(crate::fiche_du_spectacle(&ctx, k)?),
            None => None,
        };
        // L'emploi que le bulletin imprime ; un bulletin qui ne l'imprime pas n'en dit rien.
        let emploi = match &p.emploi_imprime {
            Some(e) => e.clone(),
            None => droit::emplois::EmploiEngagement::default(),
        };
        let Some(contrat) = self.contrat_de_la_paie(p)? else {
            return Err(socle::refus!("{} (rang {}) : ni l'engagement ni la paie de {} ne disent le début du contrat", self.objet.place.fichier, self.objet.place.rang, mois));
        };
        let dates_travail: Vec<Jour> = p.dates.iter().flat_map(|d| d.jours()).collect();
        // Le brut que les pieces disent, sinon celui que la compagnie a dit (`PaieVersee::brut_lu`).
        let brut = p.brut_lu();
        // LES LIGNES DE REMUNERATION QUE LES PIECES DISENT : celles du bulletin ; a defaut, le brut que la DSN declare, ou
        // celui que la compagnie a dit.
        let mut lignes_lues = p.lignes.clone();
        if lignes_lues.is_empty() {
            let libelle = if p.brut.is_some() { "brut déclaré" } else { "brut dit par la compagnie" };
            lignes_lues.push(LigneImprimee { libelle: libelle.into(), montant: brut, soumis: true, rubrique: None, paiement: None, heures: None, heures_imprimees: None });
        }
        // La quotite que la DSN declare (40.013) est, pour un salarie au mois, ses heures par mois (`quotite_contrat`) ; pour
        // un contrat d'usage, ses jours, que les jours du contrat disent (`Engagement::quotite`).
        let quotite = match p.quotite.filter(|_| nat.mensuelle()) {
            Some(droit::natures::QuotiteDuContrat::Heures(h)) => Some(socle::grandeurs::courte(h)),
            Some(droit::natures::QuotiteDuContrat::Jours(_)) | None => None,
        };
        let mut engagement = crate::Engagement {
            salarie: cle.clone(),
            nom: crate::qui_de(&sal)?,
            spectacle: spectacle.clone(),
            dates_travail,
            // Ses lignes de remuneration sont celles du bulletin (`remuneration`) : il n'a aucune ligne saisie.
            lignes: Vec::new(),
            mentions: Vec::new(),
            contrat,
            numero: self.numero_de_la_paie(p),
            mois,
            planning: Vec::new(),
            planning_lieux: BTreeMap::new(),
            jours: Jours::ZERO,
            jours_contrat: Jours::ZERO,
            date_paiement: p.verse_le,
            cout_vise: None,
            perdu_aux_conges: None,
            versement: None,
            taux_cachet: None,
            cachets: socle::grandeurs::Cachets::ZERO,
            heures: None,
            lieu: String::new(),
            lieux: BTreeMap::new(),
            emploi,
            etablissement: sal.etablissement.clone(),
            nature,
            quotite_contrat: quotite,
            quotite_reference_saisie: None,
            modalite_temps_travail_saisie: None,
            motif_recours: self.motif_recours(),
            // La DSN d'un ancien logiciel dit le dispositif (40.008) et le diplome (30.025), jamais l'annee d'apprentissage ni
            // la fin de l'alternance d'un CDI : la carte neuve les demande.
            alternance: None,
            motif_rupture: None,
            notification_rupture: None,
            preavis: None,
            dernier_jour_paye: None,
            date_modification: None,
            transaction: None,
            suspensions: Vec::new(),
            avant: None,
            periode: None,
            sans_remuneration: None,
            lignes_des_periodes: Vec::new(),
            metier: None,
            niveau: None,
            ecrit: crate::ContratEcrit::default(),
            // Ses montants sont ceux des pieces (`remuneration`) : il ne se calcule pas.
            sans_spectacle: None,
            kilometres_a_dire: None,
        };
        // Chaque ligne imprimee, avec sa ligne de remuneration quand elle est rattachee (`rattachee`).
        let mut remuneration = Vec::new();
        for l in lignes_lues {
            let rattachee = l.rattachee(&ctx)?;
            remuneration.push((l, rattachee));
        }
        let rattachees: Vec<&crate::calcul::LigneRattachee> = remuneration.iter().filter_map(|(_, r)| r.as_ref()).collect();
        let heures_annexes = (!rattachees.is_empty()).then(|| sans_zero(rattachees.iter().map(|r| r.heures_annexes).sum()));
        // SON ACTIVITE DU MOIS, par la seule regle (`activite_du_mois`) : ce qui la lit lit `PaieImportee::activite`, ou
        // une mesure tue reste vide. L'engagement, qui n'a pas de case vide pour elle, porte ce qu'elle dit ; ce qu'elle
        // tait y reste a zero, et ne s'y lit pas.
        let activite = self.activite_du_mois(mois)?;
        engagement.heures = activite.heures;
        if let Some(c) = activite.cachets {
            engagement.cachets = c;
        }
        if let Some(j) = activite.jours {
            (engagement.jours, engagement.jours_contrat) = (j, j);
        }

        // Le bareme de la paie range les bases ; ses taux se lisent sur les pieces (`calcul::bareme_pour_ranger`). Une paie
        // d'une annee dont le logiciel ne livre pas le bareme (ou la couche de la convention, `RienDeLivre`) entre dans
        // l'historique telle que le bulletin la dit : seules ses bases restent sans assiette (atelier/docs/IMPORT.md, « L'import »).
        let bar = pile_de_la_paie_importee(&ctx, &engagement, &sal, &nat)?;
        // Un regroupement n'est pas une rubrique du bareme : sa base ne se range pas.
        fn de_cotisation(l: &CotisationImprimee) -> Option<&droit::forme_bareme::IdDeCotisation> {
            match &l.cotisation {
                Some(droit::bulletins::RegroupementDeComparaison::Cotisation(id)) => Some(id),
                Some(_) | None => None,
            }
        }

        // Les lignes de cotisation du bulletin, sous leur cotisation ; une ligne que l'import n'a pas qualifiee garde
        // son libelle, sans cotisation.
        let taux = |x: Option<Taux>| x.map(socle::grandeurs::courte);
        let cotisations: Vec<CotisationImprimee> = p
            .cotisations
            .iter()
            .flatten()
            .map(|l| CotisationImprimee { taux_employeur: taux(l.taux_employeur), taux_salarie: taux(l.taux_salarie), ..l.clone() })
            .collect();

        let mut bases: BTreeMap<Assiette, crate::calcul::BaseDeCotisation> = BTreeMap::new();
        if let Some(b) = brut {
            bases.insert(Assiette::Brut, crate::calcul::BaseDeCotisation::Montant(b));
        }
        for (id, base) in p.cotisations.iter().flatten().filter_map(|l| de_cotisation(l).zip(l.base)).filter(|(_, b)| !b.est_nulle()) {
            if let Some(cle) = bar.as_ref().and_then(|b| b.rubrique(id)).and_then(|r| r.base) {
                bases.entry(cle).or_insert(base);
            }
        }
        for (code, m) in &p.bases {
            let mut cles: Vec<Assiette> = bar.iter().flat_map(|b| b.cotisations_dsn.iter()).filter(|c| c.bloc78 == *code).map(|c| c.base78).filter(|k| *k != Assiette::Zero).collect();
            cles.sort();
            cles.dedup();
            if let [cle] = &cles[..] {
                if let std::collections::btree_map::Entry::Vacant(v) = bases.entry(*cle) {
                    // Une base du bloc 78 est un montant (78.004) : une assiette qui compte des heures la refuse.
                    v.insert(crate::calcul::BaseDeCotisation::calculee(*cle, crate::calcul::BaseDeCotisation::Montant(*m))?);
                }
            }
        }
        // L'assiette de la CSG que la compagnie a dite, quand aucune piece ne la dit.
        if let Some(b) = p.base_csg_lue()? {
            bases.entry(Assiette::Csg).or_insert(crate::calcul::BaseDeCotisation::Montant(b));
        }
        // Le plafond applique : la base plafonnee, quand elle est sous le brut.
        let plafonnee = [Assiette::BrutPlafonne, Assiette::T1Mensuelle].into_iter().find_map(|k| bases.get(&k).map(|t| t.en_euros(k))).transpose()?;
        let plafond = brut.zip(plafonnee).and_then(|(b, t)| (t < b).then_some(t));
        // Le net avant impot : celui que le bulletin imprime, sinon le net paye ou le net verse plus l'impot preleve.
        let n = &p.nets;
        let net_a_payer = p.net_avant_impot.or_else(|| p.net_a_payer.or(n.net_verse).zip(n.pas).map(|(net, pas)| net + pas));
        // Les cotisations de la paie : le total que le bulletin imprime, et celles qu'il imprime apres lui (`hors_total` : les
        // facultatives, la prevoyance), dont le net est ote comme des autres.
        let apres_le_total = |part: fn(&CotisationImprimee) -> Option<Montant>| cotisations.iter().filter(|c| c.hors_total).filter_map(part).sum::<Montant>();
        let total_sal = p.cotisations_salariales.map(|t| t + apres_le_total(|c| c.montant_salarie));
        let total_pat = p.cotisations_patronales.map(|t| t + apres_le_total(|c| c.montant_employeur));

        Ok(PaieImportee {
            le: self.le(),
            engagement,
            salarie: sal,
            spectacle: spec,
            remuneration,
            heures_annexes,
            activite,
            lignes: cotisations,
            bases,
            assiette_taxe_apprentissage: p.assiette_taxe_apprentissage,
            brut,
            plafond,
            total_sal,
            total_pat,
            net_a_payer,
            net_social: p.net_social,
            net_imposable: n.net_imposable,
            cout_employeur: p.cout_employeur,
            numero_bulletin: p.bulletin.as_ref().and_then(|b| b.numero.clone()).filter(|n| !n.is_empty()),
            pas: n.pas.map(|prelevement| PasImporte {
                taux: n.taux_pas,
                type_taux: n.type_pas,
                identifiant: n.identifiant_pas.clone(),
                prelevement,
            }),
            pile: bar,
        })
    }
}

impl Importe {
    /// LE NUMERO DU CONTRAT QUE PAIE `p`, l'une de ses paies : celui de l'engagement, sinon celui que sa piece dit
    /// (`PaieVersee::numero_dit`) ; `None` : rien ne le dit.
    pub(crate) fn numero_de_la_paie(&self, p: &PaieVersee) -> Option<NumeroContrat> {
        self.carte().numero.clone().or_else(|| p.numero_dit())
    }

    /// L'IDENTITE DE SA PAIE `p` (`etats::IdentiteDePaie::d_une_piece`), telle que la compare « ce qui est deja paye ici
    /// n'est pas repris » ; `None` : l'engagement ne dit pas son salarie.
    pub fn identite_de_la_paie(&self, p: &PaieVersee) -> Option<crate::etats::IdentiteDePaie> {
        let salarie = self.carte().salarie.clone()?;
        Some(crate::etats::IdentiteDePaie::d_une_piece(salarie, self.numero_de_la_paie(p), p.periode))
    }
}

impl PaieVersee {
    /// L'EMPLOI QUE LES PIECES DE LA PAIE DISENT, champ par champ, la seule lecture de l'emploi d'une paie reprise : ce
    /// que son bulletin imprime (`emploi_imprime`) d'abord, puis ce que sa DSN declare pour le contrat (`emploi_declare`).
    /// Quand aucune ne dit le statut d'artiste ou de technicien, il se lit du code PCS-ESE des pieces si la fiche deposee
    /// de ce code le fonde (`CodePcsEse::statut_de_sa_fiche`). Un libelle d'emploi vide n'en est pas un. Rien si les
    /// pieces ne disent rien. Jamais la fiche du salarie : le metier appartient a l'engagement (`atelier/AGENTS.md`).
    pub fn emploi_des_pieces(&self) -> R<Option<droit::emplois::EmploiEcrit>> {
        use droit::emplois::EmploiEcrit;
        let (b, d) = (self.emploi_imprime.as_ref().map(|i| &i.ecrit), self.emploi_declare.as_ref());
        // Le champ que le bulletin dit, sinon celui que la DSN dit.
        fn premier<T>(b: Option<&EmploiEcrit>, d: Option<&EmploiEcrit>, f: impl Fn(&EmploiEcrit) -> Option<T>) -> Option<T> {
            b.and_then(&f).or_else(|| d.and_then(&f))
        }
        let pcs_ese = premier(b, d, |e| e.pcs_ese.clone());
        let de_sa_fiche = match &pcs_ese {
            Some(c) => c.statut_de_sa_fiche(),
            None => None,
        };
        Ok(Some(EmploiEcrit {
            emploi: premier(b, d, |e| e.emploi.clone().filter(|x| !x.is_empty())),
            statut: premier(b, d, |e| e.statut).or(de_sa_fiche),
            pcs_ese,
            code_emploi_ft: premier(b, d, |e| e.code_emploi_ft.clone()),
            statut_conventionnel: premier(b, d, |e| e.statut_conventionnel),
            statut_categoriel_rc: premier(b, d, |e| e.statut_categoriel_rc),
        })
        .filter(|e| *e != EmploiEcrit::default()))
    }

    /// LE NUMERO DU CONTRAT QUE SA PIECE DIT, LE SEUL CALCUL DU NUMERO D'UNE PAIE REPRISE : celui que la DSN deposee
    /// declare, sinon celui que son bulletin imprime ; `None` : aucune ne le dit. L'import le lit avant que l'engagement
    /// existe (`routes::importation::bulletins`), ce qui lit les paies reprises apres (`Importe::numero_de_la_paie`).
    pub fn numero_dit(&self) -> Option<NumeroContrat> {
        self.contrat.numero_declare().cloned().or_else(|| self.bulletin.as_ref().and_then(|b| b.contrat.clone()))
    }

    /// LA CLE DE LA REPRISE DES CUMULS DE L'ANNEE (`droit::fiche::RepriseDesCumuls`) : une paie reprise d'un ancien
    /// logiciel la donne, et elle seule ; ce que cet ancien logiciel avait cumule dans l'annee, ses pieces ne le disent
    /// pas, la fiche du salarie le dit (`cumuls_reprise`, lu par `conges::cumul_de_l_annee`).
    pub fn reprise_des_cumuls(&self) -> droit::fiche::RepriseDesCumuls {
        droit::fiche::RepriseDesCumuls::d_une_paie_reprise()
    }
}

/// UNE PAIE REPRISE DU SALARIE, TELLE QU'UN CALCUL D'UN AUTRE MOIS LA LIT (`reprises_du_salarie`) : ce qui a ete verse,
/// tel que les pieces le disent (`PaieVersee`), le numero du contrat qu'elle paie (`Importe::numero_de_la_paie`), sa nature et
/// ses dates quand elles sont dites. Rien ne s'y calcule : ni le bareme ou la convention de son mois.
#[derive(Debug, Clone, Serialize)]
pub struct PaieReprise {
    pub numero: Option<NumeroContrat>,
    pub nature: Option<NatureDeContrat>,
    pub contrat: Option<PeriodeOuverte>,
    pub paie: PaieVersee,
}

/// LES PAIES DU SALARIE `salarie` (la cle de sa fiche) EN `mois` REPRISES D'UN ANCIEN LOGICIEL, une par engagement
/// importe qui le paie ce mois, telles que leurs pieces les disent (`PaieReprise`). Un engagement
/// importe non actif (un contrat repris qui a continue ici, puis retire apres un envoi : `etats::desactiver`) y est
/// comme les autres : ce que l'ancien logiciel a verse l'a ete. Un engagement importe qui ne dit pas son salarie n'est
/// celui de personne : il ne fait pas refuser les calculs des autres salaries (ce qui lit ses paies et son contrat pour
/// eux-memes le refuse, `cle_ecrite`).
pub fn reprises_du_salarie(lu: &LuDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Vec<PaieReprise>> {
    let mut out = Vec::new();
    let releves = releves_jusqu_a(lu, mois)?;
    releves.stock.les_siens_se_lisent(salarie, Some(mois))?;
    // Un mois verse est un mois qu'il touche (`Importe::mois`) : sa paie suffit, que sa nature soit dite ou non.
    for i in releves.importes.iter().filter(|i| i.objet.carte().salarie.as_ref() == Some(salarie)) {
        if let Some(p) = i.paies().get(&mois) {
            // Les dates d'un contrat dont la nature reste a dire, ou qui se contredisent, ne se lisent pas : elles sont vides, et ce
            // qu'il a verse se lit. Seule la masse du plafond en a besoin, et la paie dit le mois qu'elle ne compte pas.
            let nature = i.nature();
            let contrat = if nature.is_some() { socle::echec::de_cote(i.contrat_de_la_paie(p))?.flatten() } else { None };
            out.push(PaieReprise { numero: i.numero_de_la_paie(p), nature, contrat, paie: p.clone() });
        }
    }
    Ok(out)
}

/// LA CLE DE LA REPRISE DES CUMULS QUE LA FICHE DU SALARIE `salarie` (la cle de sa fiche) MONTRE
/// (`routes::fiches::montres`) : une paie reprise de lui (celles que les calculs lisent, `reprises_du_salarie` : d'un
/// engagement importe actif ou non), d'une annee civile qu'un engagement d'ici, actif, touche aussi. Les cumuls de
/// l'annee d'une paie de cet engagement lisent alors cette paie reprise, et la reprise des cumuls de la fiche quand elle
/// ne dit pas ce qu'ils comptent (`conges::cumul_de_l_annee`). `None` : aucun calcul ne la lit.
pub fn reprise_des_cumuls_de(lu: &LuDeLaCompagnie, salarie: &IdSalarie) -> R<Option<droit::fiche::RepriseDesCumuls>> {
    let objets = stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.objets()?;
    let siens = objets.iter().filter(|o| o.carte().salarie.as_ref() == Some(salarie));
    let mut reprises: Vec<(socle::mois::Annee, &PaieVersee)> = Vec::new();
    let mut ici: Vec<(socle::mois::Annee, Option<socle::mois::Annee>)> = Vec::new();
    for o in siens {
        if let Some(p) = o.pieces() {
            reprises.extend(p.paies.iter().map(|(m, paie)| (m.annee(), paie)));
        }
        // Un engagement non actif ne touche plus aucun mois d'ici (`stock::Objet::couvre`).
        if !o.importe_seul() && !o.est_non_actif() {
            ici.push((o.premier_mois().annee(), o.dernier_mois()?.map(Mois::annee)));
        }
    }
    let touchee = |an: socle::mois::Annee| ici.iter().any(|(premier, dernier)| *premier <= an && dernier.is_none_or(|d| an <= d));
    Ok(reprises.into_iter().find(|(an, _)| touchee(*an)).map(|(_, p)| p.reprise_des_cumuls()))
}

impl Importe {
    /// SA PAIE `p` DE `mois` MISE DE COTE (`etats::PaieDeCote`), pour `pourquoi` : ce que les etats en disent, sur son
    /// contrat (`etats::paies_du_mois_de`).
    pub fn mise_de_cote(&self, ctx: &Contexte, mois: Mois, p: &PaieVersee, pourquoi: crate::etats::PourquoiDeCote) -> R<crate::etats::PaieDeCote> {
        Ok(crate::etats::PaieDeCote {
            mois,
            salarie: self.carte().salarie.clone(),
            // Le spectacle que sa paie designe ; un manque (aucune fiche ne le porte encore) le laisse vide, comme dans la
            // paie rangee (`Importe::paie`).
            spectacle: match self.spectacle_de(ctx, p) {
                Ok(s) => s,
                Err(e) if e.dit_un_manque() => None,
                Err(e) => return Err(e),
            },
            // L'etablissement que sa DSN declare, comme sa paie rangee (`Importe::paie`).
            etablissement: p.etablissement_dans(&ctx.du_mois(mois)?.entreprise),
            numero: self.numero_de_la_paie(p),
            dates: p.periode,
            qui: crate::etats::qui_de(ctx, &self.objet),
            pourquoi,
        })
    }
}

/// Tous les engagements importes, fichier par fichier. Ils se relevent une fois par geste (`disque::forme::une_fois_par_geste`,
/// sur le dossier des engagements : ce que le geste y ecrit les fait relever).
pub fn tous(lu: &LuDeLaCompagnie) -> R<Vec<Importe>> {
    let r = releves(lu)?;
    r.stock.tous_les_fichiers_se_lisent()?;
    Ok(r.importes.clone())
}

/// Les engagements importes des fichiers qui se lisent, tels que le geste les a releves, et le stock d'ou ils viennent :
/// chaque lecture juge son horizon (`Stock::tous_les_fichiers_se_lisent`, `Stock::les_fichiers_se_lisent_jusqu_a`).
struct Releves {
    importes: Vec<Importe>,
    stock: std::sync::Arc<stock::Stock>,
}

/// Les engagements importes du geste, partages : qui n'en garde qu'une part ne copie que celle-la.
fn releves(lu: &LuDeLaCompagnie) -> R<std::sync::Arc<Releves>> {
    let dossier = lu.racine.join(stock::Dossier::Engagements.nom());
    disque::forme::une_fois_par_geste(&dossier, || -> R<Releves> {
        let stock = stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?;
        let importes = stock.objets_des_fichiers_lus().iter().cloned().filter_map(Importe::de).collect();
        Ok(Releves { importes, stock })
    })
}

/// Les releves, quand chaque fichier jusqu'a `mois` se lit : un engagement importe d'un fichier d'avant peut le toucher.
fn releves_jusqu_a(lu: &LuDeLaCompagnie, mois: Mois) -> R<std::sync::Arc<Releves>> {
    let r = releves(lu)?;
    r.stock.les_fichiers_se_lisent_jusqu_a(mois)?;
    Ok(r)
}

/// Les engagements importes qui touchent `mois` (`du_mois_un_a_un`) ; un seul qui ne se lit pas refuse, en le nommant :
/// ce qui en a besoin (la DSN du mois, ses etapes) ne compte pas sans lui.
pub fn du_mois(lu: &LuDeLaCompagnie, mois: Mois) -> R<Vec<Importe>> {
    du_mois_un_a_un(lu, mois)?.into_iter().collect()
}

/// LES ENGAGEMENTS IMPORTES QUI PEUVENT TOUCHER `mois`, chacun lu pour lui seul : seuls ceux qui le peuvent
/// (`Importe::touche`) lisent leur nature, et celui dont la nature ne se lit pas rend son refus, qui le nomme, a sa
/// place ; les autres se lisent. Un fichier d'engagements illisible jusqu'a ce mois refuse (`releves_jusqu_a`).
pub fn du_mois_un_a_un(lu: &LuDeLaCompagnie, mois: Mois) -> R<Vec<R<Importe>>> {
    let mut out = Vec::new();
    for i in &releves_jusqu_a(lu, mois)?.importes {
        match i.touche(mois) {
            Ok(true) => out.push(Ok(i.clone())),
            Ok(false) => {}
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => out.push(Err(i.refus(lu, e))),
        }
    }
    Ok(out)
}

/// Un engagement importe a-t-il une paie versee en `mois` ? Sa paie suffit : aucune nature ne se lit.
pub fn un_verse_en(lu: &LuDeLaCompagnie, mois: Mois) -> R<bool> {
    Ok(releves_jusqu_a(lu, mois)?.importes.iter().any(|i| i.paies().contains_key(&mois)))
}

/// LE NUMERO D'OBJET D'UNE PAIE IMPORTEE `p` : celui que sa piece imprime, ou celui que son contrat atteste (`contrat`) ;
/// d'un contrat atteste seul, le sien. C'est lui qui designe le spectacle (regle 6) ; le titre n'en est que le nom.
pub fn numero_objet_de<'a>(p: Option<&'a PaieVersee>, contrat: Option<&'a ContratAtteste>) -> Option<&'a NumeroObjetSpectacle> {
    p.and_then(|p| p.numero_objet.as_ref()).or_else(|| contrat.and_then(|c| c.numero_objet.as_ref()))
}

/// LE SPECTACLE D'UNE PAIE IMPORTEE `p` (ou d'un contrat atteste seul, `contrat`), la seule regle : la fiche qui porte son
/// numero d'objet (`numero_objet_de`, compare par `NumeroObjetSpectacle::meme`), que l'import a creee depuis lui avec un
/// titre seulement propose ; a defaut, celle que le titre imprime designe (une fiche creee a la main, sans numero).
/// `Ok(None)` : ni numero ni titre, rien ne designe de spectacle (un permanent n'en a pas). Un numero ou un titre qui ne
/// retrouvent aucune fiche se refusent en disant ce qui manque ; le refus du titre garde sa raison (un titre ambigu, une
/// fiche illisible).
pub fn spectacle_de_la_paie(ctx: &Contexte, p: Option<&PaieVersee>, contrat: Option<&ContratAtteste>) -> R<Option<droit::contexte::IdSpectacle>> {
    let numero = numero_objet_de(p, contrat);
    if let Some(cle) = numero.and_then(|n| ctx.spectacles.iter().find(|(_, f)| f.numero_objet.dite().is_some_and(|x| x.meme(n))).map(|(k, _)| k.clone())) {
        return Ok(Some(cle));
    }
    match (numero, p.and_then(|p| p.spectacle.as_deref()).filter(|t| !t.is_empty())) {
        (None, Some(titre)) => Ok(Some(ctx.spectacle(titre)?.cle)),
        (Some(numero), Some(titre)) => match ctx.spectacle(titre) {
            Ok(s) => Ok(Some(s.cle)),
            Err(e) => Err(e.reformuler(|raison| format!("aucune fiche de spectacle ne porte le numéro d'objet {} de cette paie, et son titre ne se retrouve pas : {}", numero, raison))),
        },
        (Some(numero), None) => Err(socle::refus!("aucune fiche de spectacle ne porte le numéro d'objet {} de cette paie, qui n'imprime pas de titre", numero)),
        (None, None) => Ok(None),
    }
}

/// Les contrats attestes de tous les engagements importes (`Importe::contrat_lu`).
pub fn contrats_lus(lu: &LuDeLaCompagnie) -> R<Vec<ContratRelu>> {
    Ok(tous(lu)?.iter().map(Importe::contrat_lu).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
}

/// Les paies versees de tous les engagements importes, une par mois (`Importe::paies_lues`).
pub fn paies_lues(lu: &LuDeLaCompagnie) -> R<Vec<PaieRelue>> {
    Ok(tous(lu)?.iter().map(Importe::paies_lues).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
}

/// LA DSN DE `mois` QUE L'ANCIEN LOGICIEL A DEPOSEE : une paie importee de ce mois qu'une DSN deposee declare
/// (`CleDePaieVersee::Dsn` : son `depose_le`, son `fichier`), qu'une saisie touche aussi le mois ou non. Cette DSN n'est
/// pas faite ici et ne se refait pas ici (regle 4) : ce que la saisie ajoute a ce mois se declare dans une DSN suivante,
/// comme un contrat ajoute apres la DSN de son mois.
pub fn dsn_deposee(lu: &LuDeLaCompagnie, mois: Mois) -> R<Option<PaieRelue>> {
    let trouve = releves_jusqu_a(lu, mois)?.importes.iter().find_map(|i| i.paies().get(&mois).filter(|p| !p.contrat.d_un_bulletin()).map(|p| i.paie_lue(mois, p)));
    trouve.transpose()
}

/// L'engagement importe du salarie `cle` (la cle de sa fiche) qui commence le `debut` et touche `mois`, s'il y en a un.
pub fn celui_de(lu: &LuDeLaCompagnie, mois: Mois, cle: &IdSalarie, debut: Jour) -> R<Option<Importe>> {
    Ok(du_mois(lu, mois)?.into_iter().find(|i| i.carte().salarie.as_ref() == Some(cle) && i.carte().debut == Some(debut)))
}

/// Les contrats d'usage importes qui continuent en `mois` (`Importe::continue_apres`) : verses avant lui par l'ancien
/// logiciel, ils finissent en `mois` ou apres.
pub fn qui_continuent(lu: &LuDeLaCompagnie, mois: Mois) -> R<Vec<Importe>> {
    let mut out = Vec::new();
    // Un contrat verse avant `mois` est ecrit au fichier de son debut, d'avant `mois` ; seul celui qui finit en `mois` ou
    // apres lit sa nature.
    for i in &releves_jusqu_a(lu, mois)?.importes {
        if i.carte().fin.is_some_and(|f| f.mois_civil() >= mois) && i.continue_apres()?.is_some_and(|d| d < mois) {
            out.push(i.clone());
        }
    }
    Ok(out)
}

/// Le contrat importe que l'engagement `e` de la saisie continue : meme salarie, meme debut, meme numero, et il continue
/// apres son dernier mois verse (`continue_apres`). Il est ecrit au fichier du mois de ce debut : seuls les fichiers
/// jusqu'a lui se lisent, et seul celui qui porte ces salarie, debut et numero lit sa nature.
pub fn continue_par(lu: &LuDeLaCompagnie, e: &Carte) -> R<Option<Importe>> {
    let (Some(debut), Some(numero), Some(salarie)) = (e.debut, e.numero.as_ref(), &e.salarie) else { return Ok(None) };
    for i in &releves_jusqu_a(lu, debut.mois_civil())?.importes {
        if i.carte().salarie.as_ref() == Some(salarie) && i.carte().debut == Some(debut) && i.carte().numero.as_ref() == Some(numero) && i.continue_apres()?.is_some() {
            return Ok(Some(i.clone()));
        }
    }
    Ok(None)
}

/// LE CONTRAT `numero` DE `salarie` COMMENCE LE `debut` VIENT-IL DE L'ANCIEN LOGICIEL ? Un engagement importe porte ces
/// salarie, debut et numero : c'est lui, ou le contrat d'usage qu'il continue ici (`continue_par`). L'ecran le dit sur
/// la carte. Faux sans numero.
pub fn vient_d_un_ancien_logiciel(lu: &LuDeLaCompagnie, salarie: &IdSalarie, debut: Jour, numero: Option<&NumeroContrat>) -> R<bool> {
    let vient = |numero: &NumeroContrat| -> R<bool> {
        Ok(tous(lu)?.iter().any(|i| {
            i.carte().salarie.as_ref() == Some(salarie) && i.carte().debut == Some(debut) && i.carte().numero.as_ref() == Some(numero)
        }))
    };
    Ok(numero.map(vient).transpose()?.is_some_and(|oui| oui))
}

/// LE NUMERO QU'UNE DSN DE L'ANCIEN LOGICIEL A DECLARE pour l'engagement `o` : celui de sa derniere paie importee
/// qu'une DSN deposee declare (`CleDePaieVersee::Dsn`, S21.G00.40.009). Cette DSN est partie : le numero est lu, il ne
/// se dit plus et ne change plus (`numeros::a_la_validation`). `None` pour un engagement d'ici, ou repris des seuls
/// bulletins.
pub fn numero_declare(o: &Objet) -> R<Option<NumeroContrat>> {
    let Some(pieces) = o.pieces() else { return Ok(None) };
    Ok(pieces.paies.values().rev().find_map(|p| p.contrat.numero_declare()).cloned())
}

/// Une DSN de l'ancien logiciel a-t-elle declare le numero du contrat de `salarie` commence le `debut`
/// (`numero_declare`, lu sur l'engagement repris qui le porte) ?
pub fn numero_declare_du_contrat(lu: &LuDeLaCompagnie, salarie: &IdSalarie, debut: Jour) -> R<bool> {
    for i in tous(lu)?.iter().filter(|i| i.carte().salarie.as_ref() == Some(salarie) && i.carte().debut == Some(debut)) {
        if numero_declare(&i.objet)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Importe {
    /// LES JOURS DU CONTRAT ENTIER (S21.G00.40.013 d'un contrat d'usage : `Engagement::quotite`) d'un contrat qui continue
    /// ici, `propres` etant ceux que la saisie lui donne : les jours que les bulletins importes impriment, plus les siens ;
    /// a defaut d'un bulletin pour chaque mois verse, la quotite que la DSN deposee a declaree pour ce contrat (elle le
    /// dit pour le contrat entier, `norme-dsn/texte/bloc-S21.G00.40.txt`). `None` quand aucune piece ne les donne.
    pub fn jours_du_contrat_continue(&self, propres: socle::compte::Compte) -> Option<Jours> {
        let jours = |p: &PaieVersee| -> Option<socle::compte::Compte> {
            let n: socle::compte::Compte = p.dates.iter().map(|d| socle::compte::Compte::de(d.jours())).sum();
            (!n.est_nul()).then_some(n)
        };
        let lus: Option<Vec<socle::compte::Compte>> = self.paies().values().map(jours).collect();
        if let Some(l) = lus.filter(|l| !l.is_empty()) {
            return Some(Jours::du_compte(l.into_iter().sum::<socle::compte::Compte>().et(propres)));
        }
        // La quotite que la DSN deposee declare (S21.G00.40.013) en journees : des jours entiers.
        let dernier = self.paies().values().last()?;
        match dernier.quotite? {
            droit::natures::QuotiteDuContrat::Jours(j) => Some(j).filter(|q| *q > Jours::ZERO).and_then(socle::grandeurs::entiere),
            droit::natures::QuotiteDuContrat::Heures(_) => None,
        }
    }
}

/// Le refus d'un geste sur un engagement importe : il se lit, il ne se modifie pas.
pub fn refus(qui: &str, debut: Jour) -> String {
    let jour = debut.jj_mm_aaaa();
    format!(
        "L'engagement de {} du {} est importé : il se lit tel que l'ancien logiciel l'a déclaré, il ne se modifie pas, ne se \
         recalcule pas et ne se supprime pas. Rien n'est écrit.",
        qui, jour
    )
}

// ------------------------------------------------------------------ l'ecriture

/// UN ENGAGEMENT IMPORTE A ECRIRE : l'engagement lui-meme (son salarie, ses bornes, son numero, ce qui a ete dit de lui :
/// la carte de son premier mois), et ses pieces.
#[derive(Debug, Clone)]
pub struct Neuf {
    pub carte: Carte,
    pub pieces: Pieces,
}

/// LE CONTRAT DE PERMANENT QUI CONTINUE ICI : sa nature est dite et payee au mois, il a ete verse le dernier mois repris
/// (`dernier`), et il ne finit pas avant le mois qui suit.
fn continue_ici(carte: &Carte, pieces: &Pieces, dernier: Mois) -> R<bool> {
    let mensuel = carte.nature.map(|n| n.proprietes().map(|x| x.mensuelle())).transpose()?.is_some_and(|m| m);
    let premier_jour_suivant = dernier.suivant().premier_jour();
    Ok(mensuel && pieces.paies.contains_key(&dernier) && carte.fin.is_none_or(|f| f >= premier_jour_suivant))
}

/// LE MOIS D'ENTREE D'UN ENGAGEMENT IMPORTE, le fichier qui le porte (`ecrire_tous`), `dernier` etant le dernier mois
/// repris.
fn mois_d_entree(carte: &Carte, pieces: &Pieces, dernier: Option<Mois>) -> R<Mois> {
    Ok(match (dernier, carte.debut) {
        (Some(d), _) if continue_ici(carte, pieces, d)? => d.suivant(),
        (_, Some(premier)) => premier.mois_civil(),
        _ => pieces.paies.keys().next().copied().ok_or_else(|| socle::refus!("un engagement importé sans début ni paie"))?,
    })
}

/// ECRIT LES ENGAGEMENTS IMPORTES, tous : chacun dans le fichier de son mois d'entree -- le mois ou il commence (son
/// `debut`, sinon le premier mois ou il a ete verse), ou, pour le contrat de permanent qui continue ici (`continue_ici`),
/// le mois qui suit le dernier mois repris : son premier mois neuf. Ils vont apres les engagements de la saisie. Ceux qui
/// y etaient s'en vont ; rien d'autre ne change. LE MEME CONTRAT DEJA ECRIT (meme salarie, un mois verse en commun) garde
/// ce qui a ete dit de lui et ce que la saisie lui a ecrit ; seules ses pieces se remplacent (ce qu'une DSN qui arrive
/// declare autrement se remplace ensuite, et se dit : `routes::importation::nature::la_dsn_fait_foi`). Rend les fichiers
/// ecrits. Chacun porte son numero d'engagement : le meme contrat garde le sien, un contrat neuf en recoit un, de l'annee
/// du jour `le` du geste (`numero_d_engagement::donner`).
pub fn ecrire_tous(lu: &LuDeLaCompagnie, importes: Vec<Neuf>, le: &Jour) -> R<Vec<PathBuf>> {
    let racine = &lu.racine;
    let existants = tous(lu)?;
    let dernier = importes.iter().flat_map(|e| e.pieces.paies.keys().copied()).max();
    let mut repris = vec![false; existants.len()];
    let mut par_mois: BTreeMap<Mois, Vec<stock::Ecrit>> = BTreeMap::new();
    for mut e in importes {
        let salarie = &e.carte.salarie;
        let meme = (0..existants.len()).find(|&k| {
            let x = &existants[k];
            !repris[k] && x.carte().salarie == *salarie && x.paies().keys().any(|m| e.pieces.paies.contains_key(m))
        });
        let mut ecrit = stock::Ecrit { saisie: stock::Saisie { carte: e.carte.clone(), ..Default::default() }, ..Default::default() };
        if let Some(k) = meme {
            repris[k] = true;
            let x = &existants[k].objet.brut;
            if e.carte.nature.is_none() && x.saisie.carte.nature.is_some() {
                ecrit = (**x).clone();
                e.carte = ecrit.saisie.carte.clone();
            }
            // Le meme contrat garde son numero d'engagement.
            ecrit.numero_d_engagement = x.numero_d_engagement;
        }
        let mois = mois_d_entree(&e.carte, &e.pieces, dernier)?;
        ecrit.importe = Some(e.pieces);
        // Un contrat qui revient tel qu'il etait ecrit (sans mois verse en commun : `meme` ne le trouve pas) est le meme :
        // il garde aussi son numero.
        if meme.is_none() {
            let tel_quel = (0..existants.len()).find(|&k| !repris[k] && existants[k].objet.brut.saisie == ecrit.saisie && existants[k].objet.brut.importe == ecrit.importe);
            if let Some(k) = tel_quel {
                repris[k] = true;
                ecrit.numero_d_engagement = existants[k].objet.brut.numero_d_engagement;
            }
        }
        // Un contrat importe pour la premiere fois (ou ecrit avant que le numero n'existe) recoit le sien.
        if ecrit.numero_d_engagement.is_none() {
            ecrit.numero_d_engagement = Some(crate::numero_d_engagement::donner(racine, le)?);
        }
        par_mois.entry(mois).or_default().push(ecrit);
    }
    let mut touches: Vec<Mois> = existants.iter().map(|i| i.objet.fichier).collect();
    touches.extend(par_mois.keys().copied());
    touches.sort();
    touches.dedup();
    let mut ecrits = Vec::new();
    for f in touches {
        let existe = stock::lire_fichier(racine, f)?;
        // Un mois que l'import ne touche que pour en retirer n'a rien de neuf ; un fichier qui n'existe pas se cree.
        let neufs: Vec<stock::Ecrit> = par_mois.remove(&f).into_iter().flatten().collect();
        let mut contenu = match existe.clone() {
            Some(c) => c,
            None => stock::FichierDuMois::vide(f, None),
        };
        contenu.engagements.retain(|e| e.importe.is_none());
        contenu.engagements.extend(neufs);
        if existe.as_ref() == Some(&contenu) {
            continue;
        }
        if contenu.est_vide() {
            if existe.is_some() {
                ecrits.push(stock::retirer(racine, f)?);
            }
            continue;
        }
        ecrits.push(stock::poser(racine, &contenu)?);
    }
    Ok(ecrits)
}

/// Ce que devient le salaire brut qu'une compagnie dit d'une paie reprise (`dire_le_brut`).
///
/// Sort du salaire brut qu'une compagnie dit d'une paie reprise : écrit à côté des pièces, ou déjà dit ainsi : rien ne
/// change ; une pièce qui dit le brut fait foi, un autre montant se refuse, `importe::dire_le_brut`, la route
/// `importation-brut`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDuBrut {
    /// Il s'est ecrit a cote des pieces (`PaieVersee::brut_dit`).
    Ecrit,
    /// La paie le disait deja ainsi (ses pieces, ou la compagnie) : rien ne change.
    DejaDit,
}

/// CE QUE LA COMPAGNIE DIT D'UNE PAIE REPRISE DONT LES PIECES LE TAISENT (`dire_le_brut`) : son brut, l'assiette de la CSG,
/// la base de ses cotisations. Une base absente ne change pas ; dite vide (`Some(None)`), elle s'efface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChiffresDits {
    pub brut: Option<Montant>,
    pub base_csg: Option<Option<Montant>>,
    pub base_cotisations: Option<Option<Montant>>,
}

/// LES CHIFFRES `dits` QUE LA COMPAGNIE DIT DE LA PAIE REPRISE de `salarie` en `mois` que `cle` reconnait : il
/// s'ecrit a cote de ce que ses pieces disent (`PaieVersee::brut_dit`), jamais dedans (les pieces sont en lecture
/// seule), dans le fichier de son engagement, que l'engagement soit valide ou non (ce qui a ete verse n'est pas sa
/// carte). Une piece qui dit le brut fait foi : un autre montant se refuse, le meme ne change rien. Un montant nul ou
/// negatif, une paie que rien ne reconnait : refus, rien n'est ecrit.
pub fn dire_le_brut(lu: &LuDeLaCompagnie, salarie: &IdSalarie, mois: Mois, cle: &CleDePaieVersee, dits: ChiffresDits) -> R<SortDuBrut> {
    let racine = &lu.racine;
    for m in [dits.brut, dits.base_csg.flatten(), dits.base_cotisations.flatten()].into_iter().flatten().filter(|m| *m <= Montant::ZERO) {
        return Err(socle::refus!("« {} » n'est pas un salaire : rien n'est écrit.", socle::texte::virgule(m)));
    }
    let i = la_reprise(lu, salarie, mois, cle)?;
    let p = i.paies().get(&mois).ok_or_else(|| socle::fichiers::absent("paies"))?;
    match (p.brut, dits.brut) {
        (Some(b), Some(brut)) if b != brut => {
            return Err(socle::refus!(
                "Les pièces de la paie {} disent son salaire brut, {} : il ne se remplace pas. Rien n'est écrit.",
                socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)),
                socle::texte::euros(b)
            ))
        }
        _ => {}
    }
    // Ce qu'une piece dit fait foi, et ne s'ecrit pas une seconde fois.
    let brut_dit = if p.brut.is_some() { p.brut_dit } else { dits.brut.or(p.brut_dit) };
    let base_csg_dite = match dits.base_csg {
        Some(b) if p.base_csg()?.is_none() => b,
        _ => p.base_csg_dite,
    };
    let base_cotisations_dite = match dits.base_cotisations {
        Some(b) if p.base_cotisations_declaree().is_none() => b,
        _ => p.base_cotisations_dite,
    };
    if (brut_dit, base_csg_dite, base_cotisations_dite) == (p.brut_dit, p.base_csg_dite, p.base_cotisations_dite) {
        return Ok(SortDuBrut::DejaDit);
    }
    ecrire_sur_la_paie(racine, &i, mois, cle, |p| (p.brut_dit, p.base_csg_dite, p.base_cotisations_dite) = (brut_dit, base_csg_dite, base_cotisations_dite))?;
    Ok(SortDuBrut::Ecrit)
}

/// L'engagement importe de `salarie` qui porte en `mois` la paie que `cle` reconnait.
fn la_reprise(lu: &LuDeLaCompagnie, salarie: &IdSalarie, mois: Mois, cle: &CleDePaieVersee) -> R<Importe> {
    let de_la_paie = |i: &Importe| i.carte().salarie.as_ref() == Some(salarie) && i.paies().get(&mois).is_some_and(|p| p.contrat == *cle);
    du_mois(lu, mois)?.into_iter().find(de_la_paie).ok_or_else(|| {
        socle::refus!(
            "Aucune paie reprise de {} en {} n'est reconnue par « {} » : rien n'est écrit.",
            salarie,
            mois.libelle(socle::mois::Graphie::Accentuee),
            cle.dite()
        )
    })
}

/// CE QUE LA COMPAGNIE DIT D'UNE PAIE REPRISE s'ecrit a cote de ses pieces (`dire`), dans le fichier de son engagement.
fn ecrire_sur_la_paie(racine: &Path, i: &Importe, mois: Mois, cle: &CleDePaieVersee, dire: impl FnOnce(&mut PaieVersee)) -> R<()> {
    let stock::PlaceEcrite { fichier, rang } = i.objet.place;
    let mut contenu = stock::lire_fichier(racine, fichier)?.ok_or_else(|| socle::fichiers::absent("engagements"))?;
    let paie = contenu
        .engagements
        .get_mut(rang)
        .and_then(|e| e.importe.as_mut())
        .and_then(|pieces| pieces.paies.get_mut(&mois))
        .filter(|p| p.contrat == *cle)
        .ok_or_else(|| socle::refus!("{} : l'engagement {} a changé pendant l'écriture ; rien n'est écrit.", fichier, rang + 1))?;
    dire(paie);
    stock::poser(racine, &contenu)?;
    Ok(())
}

/// LA COMPAGNIE CHOISIT, DE LA DSN ET DU BULLETIN, CELUI DONT ELLE RETIENT L'ACTIVITE pour la paie reprise de `salarie` en
/// `mois` que `cle` reconnait : `bulletin`, le sien ; sinon la DSN. Rend la paie telle qu'elle est ensuite. Une paie dont les
/// pieces comptent pareil, ou qui le retient deja, ne change pas.
pub fn retenir_l_activite(lu: &LuDeLaCompagnie, salarie: &IdSalarie, mois: Mois, cle: &CleDePaieVersee, bulletin: bool) -> R<PaieVersee> {
    let i = la_reprise(lu, salarie, mois, cle)?;
    let mut p = i.paies().get(&mois).cloned().ok_or_else(|| socle::fichiers::absent("paies"))?;
    if let Some(b) = p.activite_du_bulletin.as_mut().filter(|b| b.retenue != bulletin) {
        b.retenue = bulletin;
        let choisie = *b;
        ecrire_sur_la_paie(&lu.racine, &i, mois, cle, |p| p.activite_du_bulletin = Some(choisie))?;
    }
    Ok(p)
}

/// CE QUE L'IMPORT COMPLETE DE LUI-MEME : ce que les pieces ne disaient pas et que la personne dit apres l'import (la
/// nature d'un contrat de permanent, son numero). `completer` recoit chaque engagement importe NON VALIDE (sa carte, a
/// changer, et ses pieces) ; un engagement valide a ete dit et arrete : sa carte ne se change plus ici. SEULE LA CARTE
/// CHANGE : sa saisie d'ici (avenants, faits des mois), ses versions, son numero donne restent ; un engagement dont la
/// carte ne change pas ne se reecrit pas. Celui dont le mois d'entree change avec sa carte (`mois_d_entree`) passe dans
/// le fichier de ce mois, a la place de son mois d'origine parmi les importes. Rend combien ont change.
pub fn completer(lu: &LuDeLaCompagnie, mut completer: impl FnMut(&mut Carte, &Pieces) -> bool) -> R<usize> {
    let racine = &lu.racine;
    let tous = tous(lu)?;
    let dernier = tous.iter().flat_map(|i| i.paies().keys().copied()).max();
    // (fichier, rang, mois d'entree, l'engagement tel qu'il s'ecrit)
    let mut changes: Vec<(Mois, usize, Mois, stock::Ecrit)> = Vec::new();
    for i in tous.iter().filter(|i| !i.objet.est_valide()) {
        let mut carte = i.carte().clone();
        if !completer(&mut carte, i.pieces()) || carte == *i.carte() {
            continue;
        }
        let mois = mois_d_entree(&carte, i.pieces(), dernier)?;
        let mut ecrit = (*i.objet.brut).clone();
        // Un numero que la carte recoit n'est plus celui que le moteur avait donne (`numero_pour`) : il se lit, il ne se
        // reforme pas (regle 4).
        if carte.numero != i.carte().numero {
            ecrit.numero_pour = None;
        }
        ecrit.saisie.carte = carte;
        changes.push((i.objet.place.fichier, i.objet.place.rang, mois, ecrit));
    }
    let mut fichiers: Vec<Mois> = changes.iter().flat_map(|(f, _, m, _)| [*f, *m]).collect();
    fichiers.sort();
    fichiers.dedup();
    for f in fichiers {
        let mut contenu = match stock::lire_fichier(racine, f)? {
            Some(c) => c,
            None => stock::FichierDuMois::vide(f, None),
        };
        // Ceux qui restent dans ce fichier se remplacent a leur rang ; ceux qui en partent s'en vont (du dernier rang au
        // premier, pour que les rangs lus tiennent) ; ceux qui y arrivent vont apres.
        let mut partent: Vec<usize> = Vec::new();
        for (de, rang, vers, ecrit) in &changes {
            if *de != f {
                continue;
            }
            let place = contenu.engagements.get_mut(*rang).ok_or_else(|| socle::refus!("{} : l'engagement {} a disparu", f, rang + 1))?;
            if *vers == f {
                *place = ecrit.clone();
            } else {
                partent.push(*rang);
            }
        }
        partent.sort_unstable_by(|a, b| b.cmp(a));
        for rang in partent {
            contenu.engagements.remove(rang);
        }
        // L'ordre des engagements importes d'un fichier est celui de leur mois d'origine, puis de leur rang : ceux qui
        // viennent d'un mois d'avant se placent devant les importes deja la, ceux d'un mois d'apres, derriere. L'ordre ne
        // depend pas de celui ou la compagnie a repondu.
        let arrivent = |avant: bool| changes.iter().filter(move |(de, _, vers, _)| *vers == f && if avant { *de < f } else { *de > f }).map(|(_, _, _, e)| e.clone());
        let premier_importe = contenu.engagements.iter().take_while(|e| e.importe.is_none()).count();
        let derriere: Vec<stock::Ecrit> = arrivent(false).collect();
        contenu.engagements.splice(premier_importe..premier_importe, arrivent(true));
        contenu.engagements.extend(derriere);
        if contenu.est_vide() {
            stock::retirer(racine, f)?;
        } else {
            stock::poser(racine, &contenu)?;
        }
    }
    Ok(changes.len())
}
