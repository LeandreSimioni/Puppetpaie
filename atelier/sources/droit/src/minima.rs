//! Les minima conventionnels : la table livree (`minima-conventionnels.json`, une grille par convention), lue par sa
//! forme (`Table`, la seule lecture : `table`), ses paliers, les accords de salaires qui la suivent et depuis quand ils
//! lient une compagnie, et ce qu'un minimum est. Les confronter a une paie, et l'avertir, est l'affaire de l'engagement
//! (`engagement::minima`).

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use crate::fiche::Lue;
use socle::date::{Duree, EnJours, EnMois, Jour};
use socle::fichiers::CheminRelatif;

/// Les minima conventionnels livres, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("minima-conventionnels.json");
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, HeuresParUnite, MontantUnitaire, Points, Taux};

use crate::forme_bareme::OrganisationPatronale;

use crate::source::{forme_notee, regle, regles};
use socle::valeur_de_texte::{Borne, MontantDUneCase, Mots, MotsDuTexte};

// ------------------------------------------------------------ la forme du fichier

forme_notee! {
    /// `donnees/minima-conventionnels.json` : une grille par convention, par son IDCC.
    pub struct Table {
        pub conventions: BTreeMap<crate::fiche::Idcc, Convention>,
    }
}

forme_notee! {
    /// UNE CONVENTION, OU UN ACCORD DE SALAIRES QUI SUIT SA GRILLE (`accords`, de la meme forme) : le texte qui la donne
    /// (`texte`, sa premiere partie dans la phrase d'un avertissement), le lien vers la convention, et ses grilles. Chaque
    /// convention n'en porte qu'une partie : la 3090 par annexe (`annexes`, `clauses_communes`), la 1285 par partie
    /// (`annexes`) et ses accords, la 2642 et la 3097 leurs tables propres, toutes des
    /// grilles (`grilles`, `grilles_complementaires`). Un accord porte les montants
    /// des parties de la convention (`annexes`) qu'il fixe : un minimum releve les reprend, et se lit dans la grille qui
    /// lie la compagnie au jour de la paie (`grille_au`, `Convention::montant_du`).
    pub struct Convention {
        /// L'accord, tel qu'une valeur du bareme le nomme (`accord`).
        pub id: Option<AccordDeSalaires>,
        pub libelle: Option<String>,
        pub texte: Option<String>,
        pub lien: Option<socle::adresse::Url>,
        pub en_vigueur: Option<Jour>,
        pub etendu: Option<bool>,
        /// Le jour ou l'extension de l'accord prend effet (sa publication au JORF).
        pub etendu_le: Option<Jour>,
        /// Les heures d'un mois a temps plein sur lesquelles ses grilles mensuelles se ramenent a l'heure (1285, 2642,
        /// 3090, 3097 ; un minimum repris a l'heure, `MontantRepris::a_l_heure`), que son texte dit au mois ou a la semaine.
        pub heures_du_mois: Option<HeuresDeLaValeur>,
        /// Les organisations d'employeurs signataires de l'accord, ecrites par leur cle du bareme
        /// (`par_organisation_patronale`) ; le nom que l'accord leur donne est dans sa source.
        pub signataires: Option<Vec<OrganisationPatronale>>,
        pub annexes: Option<BTreeMap<PartieDeLaConvention, Annexe>>,
        pub clauses_communes: Option<ClausesCommunes>,
        pub accords: Option<Vec<Convention>>,
        pub grilles: Option<Vec<Grille>>,
        /// Dans un accord : les grilles de la convention qu'il laisse telles qu'elles sont, par leur nom (`table` les y pose).
        pub grilles_gardees: Option<Vec<Mots>>,
        pub grilles_complementaires: Option<Vec<Grille>>,
        /// 2642 : la grille des fonctions, et ce qui l'a revalorisee.
        pub fonctions_revalorisees: Option<GrilleRevalorisee>,
        /// 3097, titre II : la semaine des techniciens.
        pub techniciens_du_cinema: Option<SemaineDuCinema>,
        /// 3097, titre III.
        pub artistes_du_cinema: Option<ArtistesDuCinema>,
        /// 3097, titre IV : le mois de chaque emploi repere, et son niveau.
        pub permanents_du_cinema: Option<ParLigne<MontantDeLaGrille>>,
        /// CE QUE LA CONVENTION FIXE A CHAQUE METIER QU'ELLE RELEVE, annexe par annexe et rubrique par rubrique, chaque
        /// montant et chaque regle avec son passage : l'aide d'une ligne de paie le dit
        /// (`engagement::minima::ce_que_fixe_la_convention`), et l'avertissement de minimum d'un metier releve le lit, lui
        /// seul (`engagement::minima::avertissements`). Un metier absent n'a rien de releve.
        pub metiers: Option<Vec<MetierDansLaConvention>>,
        /// CE QUE SES CLAUSES GENERALES FIXENT A TOUT UN PERSONNEL (`RubriqueDUnPersonnel`) : le releve d'un metier de ce
        /// personnel le porte une fois, au-dessus de ses annexes (`releve_du_metier`, `MetierDansLaConvention::generales`).
        pub a_tout_un_personnel: Option<Vec<RubriqueDUnPersonnel>>,
        /// Ce qu'elle doit a un salarie en deplacement ; absente : rien n'en est releve.
        pub deplacement: Option<EnDeplacement>,
    }
}

/// CE QUE LA CONVENTION DOIT A UN SALARIE EN DEPLACEMENT, dit au salarie lui-meme (la route `relecture-des-contrats`) :
/// quand c'est du, comment l'employeur le paie, et les frais qu'elle met a sa charge sans tarif (le voyage). Le repas et
/// la nuitee ont le leur au bareme (`forme_bareme::Tarifs`), qui le date.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnDeplacement {
    pub quand: RegleDeLAnnexe,
    pub paiement: RegleDeLAnnexe,
    pub frais: Vec<FraisSansTarif>,
}

/// UN FRAIS DE DEPLACEMENT QUE L'EMPLOYEUR PAIE, SANS TARIF DE LA CONVENTION : ce que c'est, ce qui en est paye (« aux
/// frais de l'employeur »), et le passage qui le dit.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FraisSansTarif {
    pub quoi: String,
    pub paye: String,
    pub source: crate::source::Fondement,
}

socle::noms_fermes! {
    /// UN PERSONNEL QU'UN TEXTE VISE en entier (`RubriqueDUnPersonnel::pour`) : les artistes, le personnel technique, le
    /// personnel administratif (ce qui n'est ni l'un ni l'autre). Un metier est de l'un d'eux (`emplois::Metier::personnel`).
    Personnel, "Personnel" {
        Artistes = "artistes",
        PersonnelTechnique = "personnel_technique",
        Administratifs = "administratifs",
    }
}

impl Personnel {
    /// Lui en entier, tel que l'aide dit a qui une annexe le fixe (« tous ses artistes »), puis a qui la convention le
    /// fixe (« tous les artistes »).
    fn en_entier(self) -> (&'static str, &'static str) {
        match self {
            Personnel::Artistes => ("tous ses artistes", "tous les artistes"),
            Personnel::PersonnelTechnique => ("tout son personnel technique", "tout le personnel technique"),
            Personnel::Administratifs => ("tout son personnel administratif", "tout le personnel administratif"),
        }
    }
}

/// A QUI UN TEXTE FIXE CE QU'IL FIXE A TOUT UN PERSONNEL (`RubriqueDUnPersonnel::pour`), tel que le texte le dit :
/// l'ensemble du personnel (« applicables à l'ensemble du personnel »), qui vaut pour tout metier, que son personnel se
/// dise ou non (`emplois::Metier::personnel`) ; ou les personnels qu'il nomme, un au moins, chacun une fois, tous s'il les
/// nomme tous (« aux artistes, techniciens et personnels administratifs »), qui ne valent que pour un metier de l'un
/// d'eux. Il s'ecrit `"tout_le_personnel"` ou la liste des personnels nommes ; ce qui n'est ni l'un ni l'autre se refuse
/// en disant quoi ecrire.
#[derive(Debug, Clone, PartialEq)]
pub enum APersonnel {
    ToutLePersonnel,
    Nommes(PersonnelsNommes),
}

/// LES PERSONNELS QU'UN TEXTE NOMME (`APersonnel::Nommes`) : un au moins, chacun une fois ; il ne se fait qu'a la lecture
/// de la donnee (`APersonnel`).
#[derive(Debug, Clone, PartialEq)]
pub struct PersonnelsNommes(Vec<Personnel>);

/// Ce que la donnee ecrit pour l'ensemble du personnel (`APersonnel::ToutLePersonnel`), le seul endroit ou il s'ecrit.
const TOUT_LE_PERSONNEL: &str = "tout_le_personnel";

impl<'de> serde::Deserialize<'de> for APersonnel {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(LecteurDAPersonnel)
    }
}

/// La lecture de `APersonnel` : un texte, l'ensemble du personnel ; une liste, les personnels nommes.
struct LecteurDAPersonnel;

impl<'de> serde::de::Visitor<'de> for LecteurDAPersonnel {
    type Value = APersonnel;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&attendu_pour())
    }

    fn visit_str<E: serde::de::Error>(self, texte: &str) -> Result<APersonnel, E> {
        if texte == TOUT_LE_PERSONNEL {
            return Ok(APersonnel::ToutLePersonnel);
        }
        Err(E::custom(format!("on attend {}, pas {}", attendu_pour(), socle::forme::citee(texte))))
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut liste: A) -> Result<APersonnel, A::Error> {
        let mut nommes: Vec<Personnel> = Vec::new();
        while let Some(p) = liste.next_element::<Personnel>()? {
            if nommes.contains(&p) {
                return Err(serde::de::Error::custom("la liste nomme chaque personnel une fois"));
            }
            nommes.push(p);
        }
        if nommes.is_empty() {
            return Err(serde::de::Error::custom(format!("la liste nomme un personnel au moins, ou l'on écrit « {} »", TOUT_LE_PERSONNEL)));
        }
        Ok(APersonnel::Nommes(PersonnelsNommes(nommes)))
    }
}

/// Ce qu'attend la lecture d'`APersonnel` : « le texte « tout_le_personnel », ou la liste des personnels que le texte
/// nomme (« a », « b » ou « c ») ».
fn attendu_pour() -> String {
    let noms: Vec<&str> = Personnel::TOUTES.iter().map(|p| p.nom()).collect();
    format!("le texte « {} », ou la liste des personnels que le texte nomme ({})", TOUT_LE_PERSONNEL, socle::forme::liste_en_clair(&noms))
}

impl APersonnel {
    /// Vaut-il pour un metier du personnel `personnel` ? L'ensemble du personnel, pour tout metier ; des personnels
    /// nommes, pour un metier de l'un d'eux.
    pub fn vise(&self, personnel: Option<Personnel>) -> bool {
        match self {
            APersonnel::ToutLePersonnel => true,
            APersonnel::Nommes(PersonnelsNommes(n)) => personnel.is_some_and(|p| n.contains(&p)),
        }
    }

    /// Ce qu'il dit, `tous` pour l'ensemble du personnel, chacun des personnels nommes par `chacun` sinon (« tous ses
    /// artistes et tout son personnel technique »).
    fn dit(&self, tous: &str, chacun: impl Fn(Personnel) -> &'static str) -> String {
        let n = match self {
            APersonnel::ToutLePersonnel => return tous.to_string(),
            APersonnel::Nommes(PersonnelsNommes(n)) => n,
        };
        let mut dit = String::new();
        for (i, p) in n.iter().enumerate() {
            if i > 0 {
                dit.push_str(if i + 1 == n.len() { " et " } else { ", " });
            }
            dit.push_str(chacun(*p));
        }
        dit
    }
}

/// CE QU'UN TEXTE FIXE A TOUT UN PERSONNEL, sans nommer ses metiers (`a_tout_un_personnel` d'une convention, ses clauses
/// generales, et d'une annexe) : les personnels qu'il vise (`pour`), la rubrique du catalogue qui le paie ou le dit, le nom
/// que l'aide lui donne, ses regles, chacune avec son passage, et le pourcentage qu'il fixe quand il en fixe un seul
/// (`pourcentage`). La seule place d'une regle qui vaut au-dela d'un metier : ecrite une fois, au niveau ou le texte la
/// pose. Le releve d'un metier de ce personnel porte celle d'une annexe dans cette annexe, a part de ce que l'annexe
/// fixe au metier (`RubriqueDeLAnnexe::du_personnel`), et celle de la convention une fois, au-dessus de ses annexes
/// (`MetierDansLaConvention::generales` ; `Convention::releve_du_metier`).
///
/// Ce que le texte ecarte de ce personnel (`sauf` : des metiers qu'il regle autrement, par le passage qui les en
/// ecarte) ne vaut pas pour eux : le releve d'un metier ecarte ne la porte pas (`vise`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubriqueDUnPersonnel {
    pub pour: APersonnel,
    pub sauf: Option<MetiersDuTexte>,
    pub rubrique: crate::catalogue::RegleDeRubrique,
    pub nom: String,
    pub regles: Vec<RegleDeLAnnexe>,
    pub pourcentage: Option<PourcentageReleve>,
    /// Les genres de spectacle auxquels l'annexe la fixe, quand elle la fixe a ce personnel dans des genres seulement
    /// (`GenreDeLAnnexe`, `RubriqueDeGenres`), que le releve d'un metier de ces genres porte avec elle, pour son
    /// libelle : ceux dont il est. Ils ne s'ecrivent pas : leur place est `Annexe::genres` et `Annexe::a_des_genres`.
    #[serde(skip)]
    pub genres: Vec<MetiersDuTexte>,
}

/// UN GENRE DE SPECTACLE QU'UNE ANNEXE REGLE A PART : sa cle (`cle`, que cite une regle de plusieurs genres), les metiers
/// que son texte y range, et le passage qui le dit (`genre`), et ce qu'elle fixe a tout un personnel de ce genre seul
/// (`a_tout_un_personnel`), ecrit une fois, a ce niveau : le releve d'un metier du genre le porte dans cette annexe, avec
/// le genre (`Convention::releve_du_metier`), et l'aide dit le genre dans le libelle
/// (`RubriqueDUnPersonnel::libelle_dans_l_annexe`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenreDeLAnnexe {
    pub cle: CleDeGenre,
    pub genre: MetiersDuTexte,
    pub a_tout_un_personnel: Vec<RubriqueDUnPersonnel>,
}

/// LA CLE D'UN GENRE DE SPECTACLE d'une annexe (`GenreDeLAnnexe::cle`) : ce par quoi chaque citation d'une regle de
/// plusieurs genres dit le sien (`CitationDUnGenre`). Une par genre de l'annexe (`table`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct CleDeGenre(String);

/// CE QU'UNE ANNEXE FIXE A TOUT UN PERSONNEL DANS PLUSIEURS GENRES DE SPECTACLE PAR LA MEME PHRASE (`Annexe::a_des_genres`) :
/// comme `RubriqueDUnPersonnel`, mais chaque regle s'ecrit une fois, avec la citation de chaque genre, qui dit son genre
/// (`RegleDeGenres`). Le releve d'un metier ne garde, de chaque regle, que les citations de ses genres, et nomme ces
/// genres seuls (`pour_les_genres`) ; un metier d'aucun de ces genres ne la porte pas.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubriqueDeGenres {
    pub pour: APersonnel,
    pub sauf: Option<MetiersDuTexte>,
    pub rubrique: crate::catalogue::RegleDeRubrique,
    pub nom: String,
    pub regles: Vec<RegleDeGenres>,
}

/// UNE REGLE QUE PLUSIEURS GENRES DE SPECTACLE D'UNE ANNEXE DISENT PAR LA MEME PHRASE (`RubriqueDeGenres`) : ce qu'elle
/// dit, une fois, et la citation de chaque genre (`citations`, deux genres au moins, chacun une fois : `table`), comme
/// une `RegleDeLAnnexe` sinon.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegleDeGenres {
    pub dit: PhraseDeRegle,
    pub citations: Vec<CitationDUnGenre>,
    pub note: Option<String>,
    #[serde(default)]
    pub chome_de_droit: bool,
}

/// LA CITATION D'UN GENRE DE SPECTACLE dans une regle de plusieurs genres (`RegleDeGenres`) : le genre (sa cle) et le
/// passage qui la pose pour lui.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitationDUnGenre {
    pub genre: CleDeGenre,
    pub source: crate::source::Fondement,
}

impl RubriqueDeGenres {
    /// Vaut-elle pour le metier `code`, du personnel `personnel` (comme `RubriqueDUnPersonnel::vise`) ?
    fn vise(&self, code: &crate::emplois::CodeEmploi, personnel: Option<Personnel>) -> bool {
        self.pour.vise(personnel) && !self.sauf.as_ref().is_some_and(|s| s.compte(code))
    }

    /// ELLE, POUR UN METIER DES GENRES `genres` (ceux de l'annexe dont il est) : chaque regle avec les seules citations de
    /// ces genres, une regle qui n'en a aucune omise, et les genres dont une citation reste, dans l'ordre de l'annexe.
    /// `None` : aucune regle ne reste.
    fn pour_les_genres(&self, genres: &[&GenreDeLAnnexe]) -> Option<RubriqueDUnPersonnel> {
        let mut cites: Vec<&CleDeGenre> = Vec::new();
        let mut regles = Vec::new();
        for g in &self.regles {
            let gardees: Vec<&CitationDUnGenre> = g.citations.iter().filter(|c| genres.iter().any(|x| x.cle == c.genre)).collect();
            if gardees.is_empty() {
                continue;
            }
            cites.extend(gardees.iter().map(|c| &c.genre));
            let sources = gardees.iter().flat_map(|c| c.source.sources()).cloned().collect();
            regles.push(RegleDeLAnnexe { dit: g.dit.clone(), source: crate::source::Fondement::Texte(sources), note: g.note.clone(), chome_de_droit: g.chome_de_droit });
        }
        if regles.is_empty() {
            return None;
        }
        Some(RubriqueDUnPersonnel {
            pour: self.pour.clone(),
            sauf: self.sauf.clone(),
            rubrique: self.rubrique.clone(),
            nom: self.nom.clone(),
            regles,
            pourcentage: None,
            genres: genres.iter().filter(|x| cites.contains(&&x.cle)).map(|x| x.genre.clone()).collect(),
        })
    }
}

/// DES METIERS QU'UN TEXTE DESIGNE PAR CE QU'ILS FONT, sans les nommer un par un : ce que l'aide en dit,
/// apres le personnel (`nom`), les metiers du catalogue que le releve y range (`metiers` : un au moins, chacun une fois,
/// chacun un metier du catalogue, que la lecture de la table verifie, `table`), et le passage qui les designe
/// (`source`). Il s'ecrit comme il se lit (`MetiersDuTexteEcrit`) ; une liste vide ou un metier nomme deux fois se
/// refusent en disant quoi ecrire. Ses metiers et son nom sont prives : il ne se fait que par cette lecture, et hors
/// d'elle sa liste reste ce qu'elle a verifie.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "MetiersDuTexteEcrit")]
pub struct MetiersDuTexte {
    nom: String,
    metiers: Vec<crate::emplois::CodeEmploi>,
    pub source: crate::source::Fondement,
}

/// La forme ecrite de `MetiersDuTexte`, avant que sa liste se verifie.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MetiersDuTexteEcrit {
    nom: String,
    metiers: Vec<crate::emplois::CodeEmploi>,
    source: crate::source::Fondement,
}

impl TryFrom<MetiersDuTexteEcrit> for MetiersDuTexte {
    type Error = String;
    fn try_from(e: MetiersDuTexteEcrit) -> Result<Self, String> {
        if e.metiers.is_empty() {
            return Err(format!("{:?} : `metiers` nomme un métier au moins ; un texte qui ne désigne aucun métier ne s'écrit pas (un `sauf` sans métier s'omet)", e.nom));
        }
        for (i, code) in e.metiers.iter().enumerate() {
            if e.metiers[..i].contains(code) {
                return Err(format!("{:?} : `metiers` nomme {} deux fois ; chaque métier s'y écrit une fois", e.nom, code));
            }
        }
        Ok(MetiersDuTexte { nom: e.nom, metiers: e.metiers, source: e.source })
    }
}

impl MetiersDuTexte {
    /// Le metier `code` en est-il ?
    pub fn compte(&self, code: &crate::emplois::CodeEmploi) -> bool {
        self.metiers.contains(code)
    }
}

/// UN POURCENTAGE QU'UN TEXTE FIXE, seul, a une rubrique (une majoration d'heures que le texte fixe a tout un personnel),
/// et le passage qui le dit : une ligne neuve de cette rubrique le prend
/// (`routes::mois::LignePreremplie`), et il se change.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PourcentageReleve {
    pub taux: socle::grandeurs::Taux,
    pub source: crate::source::Fondement,
}

impl RubriqueDUnPersonnel {
    /// Elle, comme une rubrique que l'annexe prevoit pour un metier (`RubriqueDeLAnnexe`) : sans minimum, ni regle du
    /// metier ; elle est ce que l'annexe fixe a tout un personnel (`du_personnel`).
    fn dans_l_annexe(&self) -> RubriqueDeLAnnexe {
        RubriqueDeLAnnexe {
            rubrique: self.rubrique.clone(),
            nom: self.nom.clone(),
            texte: None,
            minima: Vec::new(),
            regles: Vec::new(),
            pourcentage: None,
            du_personnel: vec![self.clone()],
            par_le_personnel_seul: true,
        }
    }

    /// Vaut-elle pour le metier `code`, du personnel `personnel` ? Il est d'un personnel qu'elle vise (`pour`), et le
    /// texte ne l'en ecarte pas (`sauf`).
    pub fn vise(&self, code: &crate::emplois::CodeEmploi, personnel: Option<Personnel>) -> bool {
        self.pour.vise(personnel) && !self.sauf.as_ref().is_some_and(|s| s.compte(code))
    }

    /// Le libelle de ses regles quand une annexe la fixe, tel que l'aide et l'information d'une ligne le disent : a qui
    /// (`pour`), dans quels genres de spectacle (`genres`), et qui le texte en ecarte (`sauf`) : « Pour tous ses
    /// artistes : », « Pour tout son personnel : », « Pour tous ses artistes, en … : », « Pour tous ses artistes, sauf
    /// … : ».
    pub fn libelle_dans_l_annexe(&self) -> String {
        let noms: Vec<&str> = self.genres.iter().map(|g| g.nom.as_str()).collect();
        let genre = if noms.is_empty() { String::new() } else { format!(", {}", noms.join(" et ")) };
        format!("Pour {}{}{} :", self.pour.dit("tout son personnel", |p| p.en_entier().0), genre, self.ecartes())
    }

    /// Le libelle de ses regles quand les clauses generales de la convention la fixent, au-dessus des annexes : « Pour
    /// tout le personnel de la convention : », « Pour tous les artistes de la convention : ».
    pub fn libelle_dans_la_convention(&self) -> String {
        format!("Pour {} de la convention{} :", self.pour.dit("tout le personnel", |p| p.en_entier().1), self.ecartes())
    }

    /// Ce que le libelle dit de qui le texte ecarte, ou rien.
    fn ecartes(&self) -> String {
        match &self.sauf {
            Some(s) => format!(", sauf {}", s.nom),
            None => String::new(),
        }
    }
}

/// LE POURCENTAGE QUE DES TEXTES FIXENT ENSEMBLE a une rubrique (`fixes` : ce que fixe chacun de ceux qui en fixent un) :
/// le leur quand tous disent le meme ; aucun quand aucun n'en fixe, ou que deux en fixent chacun un different, quel que
/// soit leur nombre et leur ordre.
fn un_seul_pourcentage<'a>(fixes: impl IntoIterator<Item = &'a PourcentageReleve>) -> Option<socle::grandeurs::Taux> {
    let mut taux = fixes.into_iter().map(|p| p.taux);
    let premier = taux.next()?;
    taux.all(|t| t == premier).then_some(premier)
}

/// UN METIER TEL QUE LA CONVENTION LE NOMME (`metiers` d'une convention) : les codes du catalogue qui le designent (le
/// musicien en a deux), et chaque annexe dont le texte le nomme, quel que soit le nom qu'elle lui donne, avec ce qu'elle
/// fixe. Une annexe qui ne le nomme pas n'y est pas : rien ne rattache un metier a une ligne que le texte ne lui donne pas.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetierDansLaConvention {
    pub metiers: Vec<crate::emplois::CodeEmploi>,
    pub annexes: Vec<MetierDansLAnnexe>,
    pub note: Option<String>,
    /// Ce que la convention (ses clauses generales) fixe a chaque personnel dont est le metier, ou a l'ensemble de son
    /// personnel (`RubriqueDUnPersonnel::pour`), que son releve porte une fois, au-dessus de ses annexes
    /// (`Convention::releve_du_metier`). Il ne s'ecrit pas dans un releve : sa place est
    /// `Convention::a_tout_un_personnel`.
    #[serde(skip)]
    pub generales: Vec<RubriqueDUnPersonnel>,
}

/// CE QU'UNE ANNEXE, OU UNE PARTIE DE LA CONVENTION, FIXE A UN METIER (`annexe` : sa partie, une cle de
/// `Convention::annexes`, que la lecture de la table verifie) : le nom qu'elle lui donne, et chaque rubrique de paie
/// qu'elle prevoit pour lui. Aucune : elle le nomme sans lui fixer de minimum (une nomenclature des emplois, CCNEAC,
/// XI.2.2, KALIARTI000026922481), ce que son releve dit (`MetierDansLaConvention::ne_fixe_rien`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetierDansLAnnexe {
    pub annexe: PartieDeLaConvention,
    /// Le nom que l'annexe donne au metier (« Artiste marionnettiste », « Musicien(ne) »).
    pub nom: String,
    pub rubriques: Vec<RubriqueDeLAnnexe>,
}

/// UNE RUBRIQUE DE PAIE QU'UNE ANNEXE PREVOIT POUR UN METIER : la rubrique du catalogue qui la paie (`rubriques-base.json`),
/// le nom que l'annexe lui donne, ses minimums (chacun ce qu'il paie et son palier) et ses regles sans montant, chacun
/// avec le passage du texte qui le dit (`source` : la convention, l'article de son texte servi, et le passage recopie). La rubrique est
/// celle du catalogue qui a le meme sens que le nom du texte (le « Cachet par représentation » est le `cachet`) ; le nom
/// du texte est ce que l'aide dit.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubriqueDeLAnnexe {
    pub rubrique: crate::catalogue::RegleDeRubrique,
    /// Le nom que l'annexe donne a ce qu'elle paie (« Cachet par représentation »).
    pub nom: String,
    /// Le texte de salaires qui fixe ses minimums, le plus recent qui en dit quelque chose (« avenant du 21/07/2025 ») :
    /// ce que l'avertissement de minimum cite. Absent : ses minimums se datent, le texte cite est celui de la grille qui
    /// lie la compagnie au jour de la paie (`grille_au`) : une convention qui a des accords de salaires l'omet, sauf
    /// pour un montant qu'aucun ne change, et une convention qui n'en a pas l'ecrit toujours (`table` refuse l'ecart).
    pub texte: Option<String>,
    /// Ses minimums. Aucun pour une rubrique dont la convention fixe le tarif (le repas, la nuitee) : son montant n'a
    /// qu'une place, le bareme (`tarifs_conventionnels`), que l'aide, l'avertissement et le calcul lisent par
    /// `engagement::tarif_conventionnel`, avec la source des tarifs, ou l'aide prend les passages qui le portent
    /// (`engagement::tarif_et_passages`).
    pub minima: Vec<MinimumDeLAnnexe>,
    /// Les regles que l'annexe fixe a ce metier. Absentes : elle ne lui en fixe aucune ; une liste vide se refuse
    /// (`regles_ecrites`).
    #[serde(default, deserialize_with = "regles_ecrites")]
    pub regles: Vec<RegleDeLAnnexe>,
    /// Le pourcentage que le texte fixe, seul, a cette rubrique pour ce metier (`PourcentageReleve`) ; absent : il n'en
    /// fixe pas un seul. Celui que l'annexe fixe a tout un personnel reste avec lui (`du_personnel`).
    pub pourcentage: Option<PourcentageReleve>,
    /// Ce que l'annexe fixe a tout un personnel dont est le metier pour cette rubrique, chacun avec les personnels qu'il
    /// vise et ses regles, que son releve y porte a part des siennes (`Convention::releve_du_metier`) : l'aide les dit
    /// une fois, au niveau de l'annexe, en nommant a qui. Il ne s'ecrit pas dans un releve : sa place est
    /// `Annexe::a_tout_un_personnel`.
    #[serde(skip)]
    pub du_personnel: Vec<RubriqueDUnPersonnel>,
    /// L'annexe ne la fixe pas au metier : seul ce qu'elle fixe a tout un personnel dont il est la porte dans son releve
    /// (`RubriqueDUnPersonnel::dans_l_annexe`). Il ne s'ecrit pas : une rubrique ecrite dans un releve est fixee au metier.
    #[serde(skip)]
    pub par_le_personnel_seul: bool,
}

/// UN MINIMUM QU'UNE ANNEXE FIXE, pour une unite de sa rubrique : ce qu'il paie, en peu de mots (`quoi`), le palier ou
/// il vaut (`palier` ; aucun : il vaut toujours), et son montant (`Convention::montant_du`). Sans montant : le cas que
/// le texte nomme sans montant qui se lise (une case vide de sa grille, un nombre abime), que le passage cite ; il peut
/// valoir comme un autre, et le plus bas ne se sait plus (`RubriqueDeLAnnexe::minimum_pour`) ; l'aide le dit (« le texte
/// n'en donne pas le montant »), et sa note dit pourquoi, pour le releve. Il s'ecrit a plat (`MinimumEcrit`).
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "MinimumEcrit")]
pub struct MinimumDeLAnnexe {
    pub quoi: String,
    pub palier: Option<PalierDuMinimum>,
    pub montant: Option<MontantDuMinimum>,
    /// La journee qu'il paie en plusieurs cachets ensemble, quand le texte fixe le minimum de leur somme
    /// (`JourneeEnCachets`). Absente : il paie une unite de sa rubrique.
    pub journee: Option<JourneeEnCachets>,
    /// Ce qu'il attend de la fiche du salarie, quand le texte le fixe a ceux dont la fiche dit une case
    /// (`SiSalarie` : l'echelon que l'employeur attribue a un emploi autre qu'artistique de la CCNEAC, X.4.1,
    /// KALIARTI000026922483). Il peut valoir tant que la fiche ne dit pas autre chose (`peut_valoir`) : une case vide
    /// laisse valoir chacun, et le plus bas se compare. Absente : il vaut pour tout salarie.
    pub si_salarie: Option<SiSalarie>,
    pub source: crate::source::Fondement,
    /// Ce que le releve note du minimum (pourquoi le texte n'en donne pas le montant : une case vide, un nombre abime),
    /// que l'aide ne dit pas. Absente : rien a noter.
    pub note: Option<String>,
}

impl MinimumDeLAnnexe {
    /// Ce qu'il paie, tel que l'aide et l'avertissement le disent : son `quoi`, et la part du cachet qu'il reprend s'il
    /// n'en reprend qu'une part (`CachetRepris::part`), lue de sa seule place.
    pub fn dit(&self) -> String {
        match &self.montant {
            Some(MontantDuMinimum::DeLaGrille(CachetRepris { part: Some(p), .. })) => format!("{}, {} du cachet", self.quoi, socle::texte::pourcent(*p)),
            _ => self.quoi.clone(),
        }
    }

    /// Le tarif du bareme qu'il reprend (`TarifRepris`), ou rien.
    pub fn tarif_repris(&self) -> Option<crate::forme_bareme::TarifDeLaConvention> {
        match &self.montant {
            Some(MontantDuMinimum::DuTarif(t)) => Some(t.tarif),
            _ => None,
        }
    }
}

/// LE PALIER D'UN MINIMUM RELEVE, selon ce que ses bornes comptent, tel que son texte le dit, avec ses bornes dans la
/// grandeur qu'il compte (`BornesDuPalier`) : les representations du salarie dans le mois, des cachets ; les heures par
/// semaine du contrat de l'engagement (« Salaire contrat de 6 heures semaine », « Salaire contrats de plus de 6 heures
/// semaine », 3090, avenant du 21/07/2025, KALIARTI000053721754), des heures ; ce que le logiciel ne compte pas, des
/// cachets. Il s'ecrit a plat (`MinimumEcrit`).
///
/// Le palier d'un minimum relevé : ses bornes, et ce qu'elles comptent, que le relevé dit pour chaque minimum
/// (`compte`) : les représentations du salarié dans le mois, les heures par semaine du contrat, ou ce que le logiciel
/// ne compte pas (les journées de répétition du spectacle, les représentations prévues au contrat, une grille qui ne
/// dit pas sur quelle période), et chacun de ces paliers peut alors valoir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PalierDuMinimum {
    RepresentationsDuMois(BornesDuPalier<Cachets>),
    HeuresParSemaineDuContrat(BornesDuPalier<Heures>),
    NonCompte(BornesDuPalier<Cachets>),
}

/// LES BORNES D'UN PALIER, dans la grandeur qu'il compte : la basse (`de`) et la haute (`jusqu_a`) ; une absente : sans
/// borne de ce cote.
///
/// Les bornes d'un palier, chacune avec sa grandeur : des cachets, des heures) et son sens : comprise (`de`, `jusqu_a`)
/// ou stricte (`plus_de`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BornesDuPalier<G> {
    pub de: Option<BorneDuPalier<G>>,
    pub jusqu_a: Option<BorneDuPalier<G>>,
}

/// UNE BORNE D'UN PALIER : sa valeur, dans la grandeur que le palier compte, et son sens (`SensDeLaBorne`) : comprise
/// (« de 1 à 4 représentations », « contrat de 6 heures semaine »), ou stricte (« plus de 6 heures semaine »).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorneDuPalier<G> {
    pub valeur: G,
    pub sens: SensDeLaBorne,
}

/// LE SENS D'UNE BORNE DE PALIER (`BorneDuPalier`) : la valeur de la borne est dans le palier (comprise), ou non
/// (stricte : « plus de »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensDeLaBorne {
    Comprise,
    Stricte,
}

impl<G: PartialOrd + Copy> BornesDuPalier<G> {
    /// `n` est-il dans le palier ? Au-dessus de sa borne basse (ou egal, comprise) et au-dessous de sa haute (ou egal,
    /// comprise).
    pub fn contient(&self, n: G) -> bool {
        let au_dessus = self.de.is_none_or(|d| match d.sens {
            SensDeLaBorne::Comprise => n >= d.valeur,
            SensDeLaBorne::Stricte => n > d.valeur,
        });
        let au_dessous = self.jusqu_a.is_none_or(|j| match j.sens {
            SensDeLaBorne::Comprise => n <= j.valeur,
            SensDeLaBorne::Stricte => n < j.valeur,
        });
        au_dessus && au_dessous
    }
}

impl PalierDuMinimum {
    /// Ce que ses bornes comptent, tel que le releve l'ecrit (`compte`).
    pub fn comptent(&self) -> CeQueComptentLesPaliers {
        match self {
            PalierDuMinimum::RepresentationsDuMois(_) => CeQueComptentLesPaliers::RepresentationsDuMois,
            PalierDuMinimum::HeuresParSemaineDuContrat(_) => CeQueComptentLesPaliers::HeuresParSemaineDuContrat,
            PalierDuMinimum::NonCompte(_) => CeQueComptentLesPaliers::NonCompte,
        }
    }
}

/// La forme ecrite d'un minimum releve : a plat, ses bornes et ce qu'elles comptent (`compte`) ensemble, ou rien de tout
/// cela. Ses bornes s'ecrivent dans la grandeur que `compte` dit : la basse, comprise (`de`) ou stricte (`plus_de`), et
/// la haute, comprise (`jusqu_a`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MinimumEcrit {
    quoi: String,
    compte: Option<CeQueComptentLesPaliers>,
    de: Option<socle::forme::Nombre>,
    plus_de: Option<socle::forme::Nombre>,
    jusqu_a: Option<socle::forme::Nombre>,
    montant: Option<MontantDuMinimum>,
    journee: Option<JourneeEnCachets>,
    si_salarie: Option<SiSalarie>,
    source: crate::source::Fondement,
    note: Option<String>,
}

impl MinimumEcrit {
    /// Ses bornes, lues dans la grandeur `lire` ; un nombre que la grandeur refuse, ou deux bornes basses, se refusent.
    fn bornes<G>(&self, lire: impl Fn(socle::forme::Nombre) -> Result<G, String>) -> Result<BornesDuPalier<G>, String> {
        let de = match (self.de, self.plus_de) {
            (Some(_), Some(_)) => return Err("un palier a une seule borne basse, comprise (`de`) ou stricte (`plus_de`)".to_string()),
            (Some(n), None) => Some(BorneDuPalier { valeur: lire(n)?, sens: SensDeLaBorne::Comprise }),
            (None, Some(n)) => Some(BorneDuPalier { valeur: lire(n)?, sens: SensDeLaBorne::Stricte }),
            (None, None) => None,
        };
        let jusqu_a = self.jusqu_a.map(|n| lire(n).map(|valeur| BorneDuPalier { valeur, sens: SensDeLaBorne::Comprise })).transpose()?;
        Ok(BornesDuPalier { de, jusqu_a })
    }
}

impl TryFrom<MinimumEcrit> for MinimumDeLAnnexe {
    type Error = String;
    fn try_from(e: MinimumEcrit) -> Result<Self, String> {
        let a_des_bornes = e.de.is_some() || e.plus_de.is_some() || e.jusqu_a.is_some();
        let palier = match (e.compte, a_des_bornes) {
            (Some(CeQueComptentLesPaliers::RepresentationsDuMois), true) => Some(PalierDuMinimum::RepresentationsDuMois(e.bornes(|n| n.cachets())?)),
            (Some(CeQueComptentLesPaliers::HeuresParSemaineDuContrat), true) => Some(PalierDuMinimum::HeuresParSemaineDuContrat(e.bornes(|n| Ok(n.grandeur::<Heures>()))?)),
            (Some(CeQueComptentLesPaliers::NonCompte), true) => Some(PalierDuMinimum::NonCompte(e.bornes(|n| n.cachets())?)),
            (None, false) => None,
            (None, true) => return Err("un minimum à palier (`de`, `plus_de`, `jusqu_a`) dit ce que ses bornes comptent (`compte`)".to_string()),
            (Some(_), false) => return Err("un minimum sans palier (`de`, `plus_de`, `jusqu_a`) n'a rien à compter (`compte`)".to_string()),
        };
        // Un minimum qui reprend une grille de cachets en reprend le palier qui finit ou il finit : en cachets, borne
        // basse et haute comprises ; un palier strict ou en heures ne designe aucun palier de la grille.
        let mut montant = e.montant;
        if let Some(MontantDuMinimum::DeLaGrille(g)) = montant.as_mut() {
            let bornes = match palier {
                None => None,
                Some(PalierDuMinimum::RepresentationsDuMois(b) | PalierDuMinimum::NonCompte(b)) => Some(b),
                Some(PalierDuMinimum::HeuresParSemaineDuContrat(_)) => {
                    return Err(format!("un minimum qui reprend la grille de cachets `{}` a un palier en cachets, pas en heures", g.cachets))
                }
            };
            if bornes.is_some_and(|b| [b.de, b.jusqu_a].iter().flatten().any(|x| x.sens == SensDeLaBorne::Stricte)) {
                return Err(format!("un minimum qui reprend la grille de cachets `{}` a des bornes comprises (`de`, `jusqu_a`), pas `plus_de`", g.cachets));
            }
            g.jusqu_a = bornes.and_then(|b| b.jusqu_a).map(|x| x.valeur);
        }
        Ok(MinimumDeLAnnexe { quoi: e.quoi, palier, montant, journee: e.journee, si_salarie: e.si_salarie, source: e.source, note: e.note })
    }
}

socle::noms_fermes! {
    /// CE QUE COMPTENT LES BORNES D'UN PALIER DE MINIMUM (`PalierDuMinimum::comptent`), tel que le texte du minimum le
    /// dit : les representations du salarie dans le mois (« Nombre de représentations par mois »), que le logiciel
    /// compte (`CompteDuMois`) ; ou ce qu'il ne compte pas (les journees de repetition d'un spectacle, les
    /// representations sur trois mois ou prevues au contrat, une grille qui ne dit pas sur quelle periode) : chacun de
    /// ces paliers peut alors valoir ; ou les heures par semaine du contrat de l'engagement (`HeuresDuContrat`), que
    /// l'avertissement lit, et sans lesquelles il ne choisit aucun de ces paliers : il dit ce qui manque.
    CeQueComptentLesPaliers, "Ce que comptent les paliers" {
        RepresentationsDuMois = "representations_du_mois",
        HeuresParSemaineDuContrat = "heures_par_semaine_du_contrat",
        NonCompte = "non_compte",
    }
}

/// LE MONTANT D'UN MINIMUM RELEVE POUR UN METIER : ecrit la, quand l'annexe le fixe a ce metier ; ou celui que l'annexe
/// fixe a la repetition de tous ses artistes (`RepetitionDeLAnnexe`), a une grille de cachets d'autres metiers
/// (`GrilleDeCachets`), ou a plusieurs metiers sans palier (`MontantDeLAnnexe`), ou le tarif de la convention que le
/// bareme date (`TarifRepris`), qu'il reprend : un montant n'a qu'une place, que lisent le releve et les autres metiers.
///
/// Le montant d'un minimum relevé : aucun : le texte nomme le cas sans montant qui se lise, `MinimumDeLAnnexe::montant`
/// vide) : écrit pour le métier, ou repris de la répétition que l'annexe fixe à tous ses artistes, moins l'abattement
/// qu'un texte permet sur lui, ou du palier d'une grille de cachets de l'annexe qui finit où il finit, ou de la part de
/// ce palier qu'un texte fixe (« 75 % du cachet de base »), ou d'un montant que l'annexe fixe à plusieurs métiers sans
/// palier (l'indemnité vestimentaire par costume fourni, le mensuel d'un échelon d'un groupe de la CCNEAC, `montants`
/// de l'annexe), tel quel ou ramené à l'heure sur les heures du mois de la grille qui le date
/// (`MontantRepris::a_l_heure`, `Convention::heures_du_mois`), ou de la ligne d'une grille de salaires de la
/// convention (`grilles`, une ligne par fonction de la 3252, qui ne vaut que pour la population de sa grille et qu'aux
/// jours où la grille qui lie la compagnie a cette ligne, `Convention::grille_de_la_ligne` : une ligne que seule la
/// base, ou seul un accord, porte est dans au moins une grille, `table`, et ne vaut pas, sans rien refuser, les autres
/// jours ; elle prend les majorations de la grille qui valent pour le salarié, `Grille::lignes_pour`), tel quel ou,
/// d'une grille au mois, ramené à l'heure sur ses heures du mois (`LigneReprise`) (leur seule place, lue par le relevé
/// comme par les autres métiers) ; une reprise se lit dans la grille qui lie la compagnie au jour de la paie
/// (`grille_au` : la convention, ou l'accord de salaires qui la suit, chacun avec les montants de ses parties), et une
/// convention qui a des accords ne relève que des montants repris (`table`) ; une convention sans accords cite à chaque
/// rubrique son texte de salaires (`RubriqueDeLAnnexe::texte`, exigé par `table`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum MontantDuMinimum {
    Ecrit(MontantUnitaire),
    DeLaRepetition(RepetitionReprise),
    DeLaGrille(CachetRepris),
    DeLAnnexe(MontantRepris),
    DuTarif(TarifRepris),
    DUneLigne(LigneReprise),
}

impl MontantDuMinimum {
    /// La partie de la convention dont il reprend le montant ; rien pour un montant ecrit, un tarif du bareme ou la ligne
    /// d'une grille de salaires (une grille n'est pas une partie).
    pub fn partie(&self) -> Option<&PartieDeLaConvention> {
        match self {
            MontantDuMinimum::Ecrit(_) | MontantDuMinimum::DuTarif(_) | MontantDuMinimum::DUneLigne(_) => None,
            MontantDuMinimum::DeLaRepetition(r) => Some(&r.annexe),
            MontantDuMinimum::DeLaGrille(g) => Some(&g.annexe),
            MontantDuMinimum::DeLAnnexe(r) => Some(&r.annexe),
        }
    }
}

/// LE TARIF DE LA CONVENTION qu'un minimum reprend (`tarif` : son nom dans le bareme, `tarifs_conventionnels` de la
/// couche de la convention) : un montant que le texte fixe « sur la base d'un minimum » et que ses accords datent a part
/// de leurs grilles (la prime de feux de la CCNEAC, XVI.5, KALIARTI000026922455 ; « à compter du 1er septembre 2026 pour
/// les montants des indemnités et primes », accord du 01/07/2026, art. 5, KALIARTI000054981906) : il n'a qu'une place, le
/// bareme, qui le date, et le minimum le lit dans les tarifs du jour de la paie ou de l'aide
/// (`crate::forme_bareme::Tarifs`, `engagement::minima::tarifs_repris`), sans le recopier.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarifRepris {
    pub tarif: crate::forme_bareme::TarifDeLaConvention,
}

/// LA JOURNEE QU'UN MINIMUM PAIE EN PLUSIEURS CACHETS ENSEMBLE : les rubriques de ses cachets, une par cachet (« Journée
/// de 2 services (montant à verser sous la forme de 2 cachets) », deux cachets de repetition ; la journee « avec un
/// service de répétition et un service de représentation », dont la remuneration « donne lieu au versement du salaire
/// sous la forme de 2 cachets », un de repetition et un de representation : CCNEAC, X.3.3 et X.3.4, KALIARTI000037820751),
/// telles que le passage du minimum les dit. Le minimum vaut pour leur somme, un jour ou la carte paie ces cachets-la et
/// eux seuls (`paie`, `MetierDansLAnnexe::journee_pour`) ; il ne vaut pour aucun d'eux seul
/// (`RubriqueDeLAnnexe::minimum_pour`). Deux cachets au moins : une journee d'un cachet est le minimum de ce cachet.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Vec<crate::catalogue::RegleDeRubrique>")]
pub struct JourneeEnCachets(Vec<crate::catalogue::RegleDeRubrique>);

impl TryFrom<Vec<crate::catalogue::RegleDeRubrique>> for JourneeEnCachets {
    type Error = &'static str;
    fn try_from(rubriques: Vec<crate::catalogue::RegleDeRubrique>) -> Result<Self, &'static str> {
        if rubriques.len() < 2 {
            return Err("une journée payée en plusieurs cachets (`journee`) en nomme deux au moins : une journée d'un cachet est le minimum de ce cachet");
        }
        Ok(JourneeEnCachets(rubriques))
    }
}

impl JourneeEnCachets {
    /// Les rubriques de ses cachets, une par cachet.
    pub fn rubriques(&self) -> &[crate::catalogue::RegleDeRubrique] {
        &self.0
    }

    /// LA JOURNEE PAIE-T-ELLE EXACTEMENT CES CACHETS (`cachets` : par rubrique, ceux d'un jour) ? Autant de cachets de
    /// chaque rubrique qu'elle en nomme, et aucun autre.
    pub fn paie(&self, cachets: &BTreeMap<crate::catalogue::RegleDeRubrique, Cachets>) -> bool {
        let mut voulus: BTreeMap<crate::catalogue::RegleDeRubrique, Cachets> = BTreeMap::new();
        for code in &self.0 {
            *voulus.entry(code.clone()).or_insert(Cachets::ZERO) += Cachets::UN;
        }
        voulus == *cachets
    }
}

/// LE MONTANT DE L'ANNEXE qu'un minimum reprend : la partie de la convention et la cle du montant (`montants` de la
/// partie). Un minimum d'une heure que le texte fixe par un mensuel pour les heures d'un mois a temps plein (« A chaque
/// échelon correspond un salaire minimum, fixé pour 151, 40 heures de travail mensuel », CCNEAC, X.4.1,
/// KALIARTI000026922483) le ramene a l'heure (`a_l_heure`), sur les heures du mois de la grille qui le date
/// (`Convention::heures_du_mois`), comme tout mensuel ramene a l'heure (`horaire_du_mensuel`) ; absent : il reprend
/// le montant tel quel.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MontantRepris {
    pub annexe: PartieDeLaConvention,
    pub montants: CleDeGrille,
    #[serde(default)]
    pub a_l_heure: bool,
}

/// LA LIGNE D'UNE GRILLE DE SALAIRES qu'un minimum reprend : la grille, par son nom (`Grille::nom` d'une grille de la
/// convention, `Convention::grilles`), et la ligne, par sa cle (`Grille::classements` : une fonction et sa famille, un
/// niveau). Une grille qui fixe un salaire par fonction, au mois et a l'heure, a chaque fonction (« le niveau et le salaire
/// minimum mensuel brut associés pour un temps plein », « En CDDU (par heure) ») : le minimum du metier y renvoie sans
/// recopier le montant, qui se date avec la grille (`grille_au`) ; une ligne que seule une grille porte (la base, ou
/// l'accord qui la cree) ne vaut qu'aux jours ou cette grille lie la compagnie (`MinimumDeLAnnexe::peut_valoir`). Un minimum d'une heure que la grille fixe au mois le
/// ramene a l'heure (`a_l_heure`), sur les heures que sa valeur paie (`Grille::a_l_heure`) ; absent : il reprend le montant tel quel.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LigneReprise {
    pub grille: String,
    pub ligne: CleDeGrille,
    #[serde(default)]
    pub a_l_heure: bool,
}

/// UN MENSUEL RAMENE A L'HEURE, dans toute convention (le salaire de base d'un mois, la base mensuelle d'un CDDU de la
/// 2642, la valeur d'une grille au mois, un minimum repris `a_l_heure`) : `mensuel` sur les heures du mois `heures`, au
/// centime le plus proche, au pair sur le demi, dans sa forme la plus courte. Aucun texte ne fixe cet arrondi. `None` :
/// des heures nulles, que chaque appelant refuse en nommant d'ou il les a lues.
pub fn horaire_du_mensuel(mensuel: MontantUnitaire, heures: Heures) -> Option<MontantUnitaire> {
    mensuel.par_heure(heures).map(|horaire| socle::grandeurs::courte(socle::grandeurs::au_centieme_au_pair(horaire)))
}

/// LE CACHET D'UNE GRILLE DE L'ANNEXE qu'un minimum reprend : l'annexe et la cle de sa grille (`cachets`) ; le palier
/// est celui de la grille qui finit ou finit le minimum (`Palier::jusqu_a` et `PalierDuMinimum::jusqu_a`, egaux). La meme ligne de l'avenant paie deux metiers
/// (annexe 5, « Artistes interprètes du cirque et musiciens(nes) », KALIARTI000053721756). Un minimum qu'un texte fixe a
/// une part de ce cachet la dit, en pourcent (`part` : « 2 cachets égaux chacun à 75 % du cachet de base », CCN 3090,
/// annexe 6, art. 3.4.2, KALIARTI000028157911), que le passage du minimum cite ; ce dont la part depend (une autre
/// prestation le meme jour, le deuxieme jour au meme lieu) est dans son `quoi` et ses regles.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CachetRepris {
    pub annexe: PartieDeLaConvention,
    pub cachets: CleDeGrille,
    pub part: Option<socle::grandeurs::Taux>,
    /// Ou finit le palier de la grille qu'il reprend : la borne haute du palier du minimum, en cachets, comprise ;
    /// aucune : le dernier palier. Il ne s'ecrit pas : la lecture du minimum le tire de son palier
    /// (`MinimumDeLAnnexe::try_from`), et refuse un palier qui ne finit pas ainsi.
    #[serde(skip)]
    pub jusqu_a: Option<Cachets>,
}

/// LE MONTANT DE LA REPETITION D'UNE ANNEXE qu'un minimum reprend : l'annexe, lequel de ses montants, et l'abattement
/// qu'un texte permet sur lui, en pourcent (`abattement` : les repetitions du musicien de l'annexe 1, art. 2.13,
/// « le cachet de base subira un abattement de 5 % », KALIARTI000028157555), que le passage du minimum cite.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepetitionReprise {
    pub annexe: PartieDeLaConvention,
    pub repetition: MontantDeLaRepetition,
    pub abattement: Option<socle::grandeurs::Taux>,
}

/// CE QUE LE SALARIE COMPTE DANS LE MOIS, que les paliers d'un minimum releve peuvent compter
/// (`CeQueComptentLesPaliers`) : ses representations, sur ses cartes validees et la carte qu'on remplit, les cachets de sa
/// rubrique `cachet` (`engagement::minima::compte_du_salarie`) ; et les heures par semaine du contrat de cette carte
/// (`HeuresDuContrat`) ; et la population de cette carte, la face de paie de sa nature (`population` : un CDD d'usage
/// est paye a l'activite, un CDI ou un CDD au mois), que vise la grille dont un minimum reprend une ligne
/// (`MinimumDeLAnnexe::peut_valoir`) ; une carte neuve dit la sienne par sa nature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompteDuMois {
    pub representations: Cachets,
    pub heures_du_contrat: HeuresDuContrat,
    pub population: crate::natures::Paie,
}

/// LES HEURES PAR SEMAINE DU CONTRAT D'UN ENGAGEMENT, que compte un palier (`PalierDuMinimum::HeuresParSemaineDuContrat`) :
/// celles que le contrat dit (`du_contrat`), ou un contrat qui ne les dit pas (`NonDites`) : aucun de ces paliers ne se
/// choisit (`SelonLePalier::NeSeComptePas`), l'avertissement demande la case et l'aide dit chaque taux sans en choisir.
///
/// Les heures par semaine du contrat d'un engagement, que lit un palier qui les compte : dites (la case « Heures par
/// mois », lue par la seule lecture de la case, ramenée à la semaine par la seule conversion), ou non dites.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeuresDuContrat {
    ParSemaine(Heures),
    NonDites,
}

impl HeuresDuContrat {
    /// Les heures par semaine du contrat d'un engagement de nature `nature` dont la case « Heures par mois » dit `dites` :
    /// ses heures par mois, lues comme la DSN et les conges les lisent (`Nature::heures_par_mois_du_contrat`), ramenees a
    /// la semaine (`crate::natures::heures_par_semaine`, par INFERENCE). Ce que cette lecture
    /// demande (la case vide, ou nulle) : `NonDites` ; ce qu'elle refuse d'autre remonte.
    pub fn du_contrat(nature: &crate::natures::Nature, dites: Option<Heures>) -> R<HeuresDuContrat> {
        match nature.heures_par_mois_du_contrat(dites) {
            Ok(par_mois) => Ok(HeuresDuContrat::ParSemaine(crate::natures::heures_par_semaine(par_mois)?)),
            Err(e) if e.manque_une_case() => Ok(HeuresDuContrat::NonDites),
            Err(e) => Err(e),
        }
    }
}

/// CE QUE LES MINIMUMS D'UNE RUBRIQUE (ou les journees d'une annexe) DISENT POUR CE QUE LE SALARIE COMPTE
/// (`RubriqueDeLAnnexe::minimum_pour`, `MetierDansLAnnexe::journee_pour`) : le plus bas de ceux qui valent (`Vaut`) ;
/// aucun (`Aucun` : aucun ne vaut, ou l'un de ceux qui peuvent valoir n'a pas de montant qui se lise, et le plus bas ne
/// se sait pas) ; ou le premier dont le palier ne se compte pas (`NeSeComptePas` : les heures d'un contrat qui ne les
/// dit pas), et aucun taux ne se choisit : qui compare le dit.
#[derive(Debug, Clone, Copy)]
pub enum LePlusBas<'a, T> {
    Vaut(T),
    Aucun,
    NeSeComptePas(&'a MinimumDeLAnnexe),
}

/// CE QU'UN PALIER DIT DE CE QUE LE SALARIE COMPTE (`MinimumDeLAnnexe::selon_le_palier`) : il vaut, il ne vaut pas, ou
/// il ne se compte pas (les heures du contrat que le contrat ne dit pas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelonLePalier {
    Vaut,
    NeVautPas,
    NeSeComptePas,
}

socle::noms_fermes! {
    /// LES MONTANTS QU'UNE ANNEXE FIXE A LA REPETITION DE SES ARTISTES (`RepetitionDeLAnnexe`), qu'un minimum releve
    /// pour un metier peut reprendre.
    MontantDeLaRepetition, "Montant de la répétition" {
        Cachet = "cachet",
        ServiceIsole = "service_isole",
        Heure = "heure",
    }
}

/// LA PHRASE D'UNE REGLE (`RegleDeLAnnexe::dit`) : son texte, et chaque montant qu'elle dit, repris de la partie qui le
/// fixe. La donnee l'ecrit `{annexe/cle}` a la place du montant (« Ou au mois : {4/spectacle.marionnettiste.mois}. ») ; il
/// se lit dans la grille du jour (`dite`), comme un minimum repris (`MontantRepris`) : une regle ne garde pas le montant
/// d'un avenant remplace.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct PhraseDeRegle(Vec<MorceauDePhrase>);

#[derive(Debug, Clone)]
enum MorceauDePhrase {
    Texte(String),
    Montant(MontantRepris),
}

impl TryFrom<String> for PhraseDeRegle {
    type Error = String;
    fn try_from(phrase: String) -> Result<Self, String> {
        let faute = || format!("{:?} : un montant s'y écrit « {{annexe/clé}} », la partie de la convention puis la clé de ses `montants`", phrase);
        let mut morceaux = Vec::new();
        let mut reste = phrase.as_str();
        while let Some((avant, apres)) = reste.split_once('{') {
            let (cle, suite) = apres.split_once('}').ok_or_else(faute)?;
            let (annexe, montants) = cle.split_once('/').ok_or_else(faute)?;
            morceaux.push(MorceauDePhrase::Texte(avant.to_string()));
            morceaux.push(MorceauDePhrase::Montant(MontantRepris { annexe: PartieDeLaConvention::lire(annexe).map_err(|_| faute())?, montants: CleDeGrille::lire(montants).map_err(|_| faute())?, a_l_heure: false }));
            reste = suite;
        }
        if reste.contains('}') {
            return Err(faute());
        }
        morceaux.push(MorceauDePhrase::Texte(reste.to_string()));
        Ok(PhraseDeRegle(morceaux))
    }
}

impl PhraseDeRegle {
    /// La phrase, ses montants lus dans `grille` (celle du jour : `grille_au`).
    pub fn dite(&self, grille: &Convention) -> R<String> {
        let mut phrase = String::new();
        for m in &self.0 {
            match m {
                MorceauDePhrase::Texte(t) => phrase.push_str(t),
                MorceauDePhrase::Montant(r) => phrase.push_str(&socle::texte::euros(grille.montant_d_une_regle(r)?)),
            }
        }
        Ok(phrase)
    }

    /// Ses montants dans `grille`, dans l'ordre de la phrase.
    pub fn montants(&self, grille: &Convention) -> R<Vec<MontantUnitaire>> {
        self.0.iter().filter_map(|m| if let MorceauDePhrase::Montant(r) = m { Some(grille.montant_d_une_regle(r)) } else { None }).collect()
    }
}

impl RegleDeLAnnexe {
    /// Les passages qui la posent dans `grille` (`Fondement::passages_de_la_grille`).
    pub fn passages(&self, grille: &Convention) -> R<Vec<&crate::source::Source>> {
        Ok(self.source.passages_de_la_grille(&self.dit.montants(grille)?))
    }
}

/// UNE REGLE SANS MONTANT, ou avec des montants qu'aucune ligne ne compare (un salaire mensuel, une majoration), telle que
/// l'annexe la dit, en peu de mots (`dit`), et le passage qui la dit. Une regle qui vaut pour une ligne dont une date est
/// une fete que la loi rend chomee (`chome_de_droit`, `crate::feries::chome_de_droit` : le 1er mai) se dit aussi, en
/// information, sur cette ligne de la carte (`engagement::minima::jours_chomes_de_droit_travailles`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegleDeLAnnexe {
    pub dit: PhraseDeRegle,
    pub source: crate::source::Fondement,
    /// Ce que le releve note de la regle (une inference, ce que le texte tait), que l'aide ne dit pas : elle dit le
    /// texte, a qui fait la paie. Absente : rien a noter.
    pub note: Option<String>,
    /// Absente : la regle ne parle pas d'une fete chomee de droit.
    #[serde(default)]
    pub chome_de_droit: bool,
}

impl Convention {
    /// CE QUE LA CONVENTION FIXE AU METIER `code`, annexe par annexe, dans la forme d'un releve
    /// (`MetierDansLaConvention`) : chaque annexe que ses releves (`metiers`) nomment pour lui, et, pour un metier de
    /// niveau `niveau` dans la grille de fonctions (`NiveauDeLaGrille`), chaque autre annexe a ce niveau, dans la grille
    /// de l'annexe quand elle le nomme, dans celle des clauses communes sinon : la grille de l'annexe vaut la ou elle
    /// nomme la fonction ou le niveau (« Le technicien devra percevoir un salaire qui ne saurait être inférieur aux
    /// minimal prévus au titre V de la présente annexe », CCN 3090, annexe 2, III.4, art. 1er, KALIARTI000028157700),
    /// les clauses communes ailleurs (« pour toute fonction non comprise dans celle-ci, se reporter à la grille de
    /// fonction des clauses générales », annexe 3, KALIARTI000053721754). Et, pour un metier de classement `classement`
    /// dans la convention (`emplois::Metier::cle_par_classement`), chaque autre partie qui fixe quelque chose a ce
    /// classement (`Annexe::par_classement`). Rien : rien n'est releve pour lui.
    ///
    /// Un metier du personnel `personnel` porte en plus ce que la convention fixe a tout ce personnel
    /// (`a_tout_un_personnel`), sauf ce dont le texte l'ecarte (`RubriqueDUnPersonnel::vise`), chaque regle au niveau ou
    /// le texte la pose : celles d'une annexe dans cette annexe, a part des siennes (`RubriqueDeLAnnexe::du_personnel`,
    /// apres ce qui le nomme), puis celles qu'elle fixe a ce personnel dans un genre de spectacle dont il est
    /// (`Annexe::genres`), avec ce genre ; celles de ses clauses generales une fois, au-dessus de ses annexes
    /// (`MetierDansLaConvention::generales`).
    pub fn releve_du_metier(&self, code: &crate::emplois::CodeEmploi, niveau: Option<&CleDeGrille>, classement: Option<&CleDeGrille>, personnel: Option<Personnel>) -> Option<MetierDansLaConvention> {
        let mut releve = self.releve_nomme(code, niveau, classement)?;
        let du_personnel = |liste: Option<&Vec<RubriqueDUnPersonnel>>| -> Vec<RubriqueDUnPersonnel> {
            liste.into_iter().flatten().filter(|r| r.vise(code, personnel)).cloned().collect()
        };
        releve.generales = du_personnel(self.a_tout_un_personnel.as_ref());
        for a in releve.annexes.iter_mut() {
            let annexe = self.annexes.as_ref().and_then(|x| x.get(&a.annexe));
            let mut de_l_annexe = du_personnel(annexe.and_then(|x| x.a_tout_un_personnel.as_ref()));
            let siens: Vec<&GenreDeLAnnexe> = annexe.and_then(|x| x.genres.as_ref()).into_iter().flatten().filter(|g| g.genre.compte(code)).collect();
            for g in &siens {
                de_l_annexe.extend(du_personnel(Some(&g.a_tout_un_personnel)).into_iter().map(|r| RubriqueDUnPersonnel { genres: vec![g.genre.clone()], ..r }));
            }
            // Ce que plusieurs genres disent par la meme phrase, avec les seules citations des siens.
            for r in annexe.and_then(|x| x.a_des_genres.as_ref()).into_iter().flatten().filter(|r| r.vise(code, personnel)) {
                de_l_annexe.extend(r.pour_les_genres(&siens));
            }
            // Une rubrique deja la (que l'annexe fixe aussi au metier) prend ces regles a part des siennes : une rubrique,
            // une aide.
            for r in de_l_annexe.iter().map(RubriqueDUnPersonnel::dans_l_annexe) {
                match a.rubriques.iter_mut().find(|x| x.rubrique == r.rubrique) {
                    Some(x) => x.du_personnel.extend(r.du_personnel),
                    None => a.rubriques.push(r),
                }
            }
        }
        Some(releve)
    }

    /// UN DE SES RELEVES (`metiers`) NOMME-T-IL LE METIER `code` DANS LA PARTIE `partie` ? Ce que le texte de cette
    /// partie dit de ses salaries vaut alors pour lui.
    pub fn nomme_dans(&self, code: &crate::emplois::CodeEmploi, partie: &PartieDeLaConvention) -> bool {
        self.metiers.iter().flatten().filter(|m| m.metiers.contains(code)).any(|m| m.annexes.iter().any(|a| a.annexe == *partie))
    }

    /// Les metiers que ses textes designent sans les nommer un par un (`MetiersDuTexte`) : chaque genre d'une annexe, et
    /// ce que chaque texte fixe a tout un personnel ecarte (`sauf`), a chaque niveau. Seul le controle de la table les
    /// lit (`la_table_livree_se_tient`).
    #[cfg(test)]
    fn designes(&self) -> impl Iterator<Item = &MetiersDuTexte> {
        let des_annexes = self.annexes.iter().flat_map(|a| a.values());
        let genres = des_annexes.clone().flat_map(|a| a.genres.iter().flatten());
        let listes = self.a_tout_un_personnel.iter().chain(des_annexes.clone().filter_map(|a| a.a_tout_un_personnel.as_ref())).chain(genres.clone().map(|g| &g.a_tout_un_personnel));
        let de_genres = des_annexes.flat_map(|a| a.a_des_genres.iter().flatten()).filter_map(|r| r.sauf.as_ref());
        genres.map(|g| &g.genre).chain(listes.flatten().filter_map(|r| r.sauf.as_ref())).chain(de_genres)
    }

    /// Ce que la convention releve en nommant le metier `code`, son niveau `niveau` ou son classement `classement`
    /// (`releve_du_metier`).
    fn releve_nomme(&self, code: &crate::emplois::CodeEmploi, niveau: Option<&CleDeGrille>, classement: Option<&CleDeGrille>) -> Option<MetierDansLaConvention> {
        let releves: Vec<&MetierDansLaConvention> = self.metiers.iter().flatten().filter(|m| m.metiers.contains(code)).collect();
        let mut annexes: Vec<MetierDansLAnnexe> = releves.iter().flat_map(|m| m.annexes.iter().cloned()).collect();
        if let Some(cl) = classement {
            for (a, annexe) in self.annexes.iter().flatten() {
                let Some(g) = annexe.par_classement.as_ref().and_then(|p| p.get(cl)) else { continue };
                if !annexes.iter().any(|x| x.annexe == *a) {
                    annexes.push(MetierDansLAnnexe { annexe: a.clone(), nom: g.nom.clone(), rubriques: g.rubriques.clone() });
                }
            }
        }
        if let (Some(n), Some(communes)) = (niveau, self.clauses_communes.as_ref()) {
            for (a, annexe) in self.annexes.iter().flatten() {
                if annexes.iter().any(|x| x.annexe == *a) {
                    continue;
                }
                let (grille, ou) = match annexe.techniciens.as_ref().and_then(|g| g.du_niveau(n)) {
                    Some(g) => (g, None),
                    None => match communes.techniciens.as_ref().and_then(|g| g.du_niveau(n)) {
                        Some(g) => (g, Some("clauses communes")),
                        None => continue,
                    },
                };
                let nom = match ou {
                    Some(ou) => format!("{} ({})", grille.nom, ou),
                    None => grille.nom.clone(),
                };
                annexes.push(MetierDansLAnnexe { annexe: a.clone(), nom, rubriques: grille.rubriques.clone() });
            }
            annexes.sort_by(|x, y| x.annexe.cmp(&y.annexe));
        }
        if annexes.is_empty() {
            return None;
        }
        let notes: Vec<&str> = releves.iter().filter_map(|m| m.note.as_deref()).collect();
        Some(MetierDansLaConvention { metiers: vec![code.clone()], annexes, note: (!notes.is_empty()).then(|| notes.join(" ")), generales: Vec::new() })
    }

    /// LES NIVEAUX DE SA GRILLE DE FONCTIONS TECHNIQUE, ceux de sa grille par niveau (`clauses_communes`), chacun avec le
    /// nom que le texte lui donne (« Agents de maîtrise »), du plus haut au plus bas : ce qu'un engagement peut dire du
    /// niveau de son metier (`emplois::Metier::niveau_a_dire`). Aucun : elle ne range pas ses techniciens par niveau.
    pub fn niveaux_de_la_grille(&self) -> Vec<(CleDeGrille, &str)> {
        match self.clauses_communes.as_ref().and_then(|c| c.techniciens.as_ref()) {
            Some(g) => g.par_niveau().map(|(n, g)| (n, g.nom.as_str())).collect(),
            None => Vec::new(),
        }
    }

    /// Un mensuel ramene a l'heure (`horaire_du_mensuel`), sur les heures d'un mois a temps plein de cette grille, et ces
    /// heures (`heures_du_mois`) ; absentes ou nulles dans la table livree : le calcul refuse (`livree`).
    pub fn mensuel_a_l_heure(&self, mensuel: MontantUnitaire) -> R<(MontantUnitaire, Heures)> {
        let faute = || socle::echec::livree(&BASE, "heures_du_mois");
        let heures = self.heures_du_mois.as_ref().ok_or_else(faute)?.du_mois()?.ok_or_else(faute)?;
        Ok((horaire_du_mensuel(mensuel, heures).ok_or_else(faute)?, heures))
    }

    /// LE MINIMUM `montant` D'UNE RUBRIQUE (d'unite `sienne`), dans l'unite `unite` du prix qui se compare a lui : un
    /// minimum au mois se ramene a l'heure quand la ligne paie son mois a l'heure (`MetierDansLAnnexe::rubriques_d_une_ligne`) ;
    /// le montant d'un temps partiel est proportionnel a celui d'un temps complet (C. trav. L. 3123-5).
    pub fn au_prix_compare(&self, montant: MontantUnitaire, sienne: crate::catalogue::Unite, unite: crate::catalogue::Unite) -> R<MontantUnitaire> {
        match (sienne, unite) {
            (crate::catalogue::Unite::Mois, crate::catalogue::Unite::Heure) => Ok(self.mensuel_a_l_heure(montant)?.0),
            _ => Ok(montant),
        }
    }

    /// LE MONTANT DU MINIMUM `m` d'un metier qu'elle releve : le sien ; le palier de la grille de cachets qu'il reprend,
    /// qui finit ou il finit, ou la part de ce palier qu'il dit ; le montant de la partie qu'il reprend ; ou celui de la
    /// repetition de l'annexe qu'il reprend, moins son abattement ; une part ou un abattement, au centime vers zero comme
    /// tout minimum ramene a une unite
    /// (aucun texte ne dit cet arrondi) ; ou le tarif du bareme qu'il reprend, dans les tarifs du jour de la paie ou de
    /// l'aide (`tarifs` ; aucun : le logiciel ne les a pas ce jour-la). Une reprise que la table ne porte pas refuse la
    /// table a sa lecture (`table`). Rien : le texte ne lui donne pas de montant qui se lise
    /// (`MinimumDeLAnnexe::montant`), ou le logiciel n'a pas ce jour-la le tarif qu'il reprend
    /// (`MinimumDeLAnnexe::tarif_repris` dit lequel des deux).
    pub fn montant_du(&self, m: &MinimumDeLAnnexe, tarifs: Option<&crate::forme_bareme::Tarifs>) -> R<Option<MontantUnitaire>> {
        let Some(montant) = &m.montant else { return Ok(None) };
        match montant {
            MontantDuMinimum::DuTarif(t) => return Ok(tarifs.and_then(|x| x.du(t.tarif)).and_then(|n| n.0)),
            MontantDuMinimum::DUneLigne(l) => return self.ligne_reprise(l, None).map(|(montant, _)| Some(montant)),
            _ => {}
        }
        let Some(imprime) = self.montant_imprime(montant)? else { return Ok(None) };
        Ok(Some(match montant {
            MontantDuMinimum::DeLaGrille(CachetRepris { part: Some(part), .. }) => imprime.fois_taux(*part).au_centime_vers_zero(),
            MontantDuMinimum::DeLAnnexe(MontantRepris { a_l_heure: true, .. }) => {
                self.mensuel_a_l_heure(imprime)?.0
            }
            MontantDuMinimum::DeLaRepetition(r) => abattu(imprime, r.abattement),
            _ => imprime,
        }))
    }

    /// LE MONTANT QUE LE TEXTE DE CETTE GRILLE IMPRIME pour ce qu'un minimum reprend (`montant`), avant sa part, son
    /// abattement ou son passage a l'heure (`montant_du`). Rien : le texte n'en donne pas qui se lise, ou il vit
    /// ailleurs (un tarif du bareme, la ligne d'une grille).
    fn montant_imprime(&self, montant: &MontantDuMinimum) -> R<Option<MontantUnitaire>> {
        let r = match montant {
            MontantDuMinimum::DuTarif(_) | MontantDuMinimum::DUneLigne(_) => return Ok(None),
            MontantDuMinimum::Ecrit(montant) => return Ok(Some(*montant)),
            MontantDuMinimum::DeLaGrille(g) => {
                let grille = self.annexes.as_ref().and_then(|a| a.get(&g.annexe)).and_then(|a| a.cachets.as_ref()).and_then(|c| c.get(&g.cachets));
                // Le palier de la grille finit ou finit le minimum (`CachetRepris::jusqu_a`, lu avec lui).
                let jusqu_a = g.jusqu_a;
                let palier = grille.and_then(|x| x.paliers.iter().find(|p| p.jusqu_a == jusqu_a));
                return palier.map(|p| Some(p.montant)).ok_or_else(|| socle::echec::livree(&BASE, &format!("annexes.{}.cachets.{}, le palier jusqu'à {:?}", g.annexe, g.cachets, jusqu_a)));
            }
            MontantDuMinimum::DeLAnnexe(r) => return self.montant_de_la_partie(r),
            MontantDuMinimum::DeLaRepetition(r) => r,
        };
        let repetition = self.annexes.as_ref().and_then(|a| a.get(&r.annexe)).and_then(|a| a.repetition.as_ref());
        let montant = repetition.and_then(|x| match r.repetition {
            MontantDeLaRepetition::Cachet => x.cachet,
            MontantDeLaRepetition::ServiceIsole => x.service_isole,
            MontantDeLaRepetition::Heure => x.heure,
        });
        montant.map(Some).ok_or_else(|| socle::echec::livree(&BASE, &format!("annexes.{}.repetition.{}", r.annexe, r.repetition)))
    }

    /// Le montant `r` de sa partie (`montants` d'une annexe, ou des clauses communes : `CLAUSES_COMMUNES`), dans cette
    /// grille. Rien : le texte le nomme sans montant qui se lise ; une cle que la table n'a pas la refuse.
    pub(crate) fn montant_de_la_partie(&self, r: &MontantRepris) -> R<Option<MontantUnitaire>> {
        let montants = if r.annexe == CLAUSES_COMMUNES {
            self.clauses_communes.as_ref().map(|c| &c.montants)
        } else {
            self.annexes.as_ref().and_then(|a| a.get(&r.annexe)).and_then(|a| a.montants.as_ref())
        };
        let montant = montants.and_then(|x| x.get(&r.montants));
        montant.map(|x| x.montant).ok_or_else(|| socle::echec::livree(&BASE, &format!("{}.montants.{}", r.annexe, r.montants)))
    }

    /// Le montant qu'une regle dit (`PhraseDeRegle`) : elle ne nomme que des montants que chaque grille imprime (`table`).
    fn montant_d_une_regle(&self, r: &MontantRepris) -> R<MontantUnitaire> {
        self.montant_de_la_partie(r)?.ok_or_else(|| socle::echec::livree(&BASE, &format!("{}.montants.{}", r.annexe, r.montants)))
    }

    /// LES PASSAGES QUI FIXENT LE MINIMUM `m` DANS CETTE GRILLE : un minimum repris cite le texte de chaque grille, et
    /// l'aide ouvre celui du jour (`Fondement::passages_de_la_grille`).
    pub fn passages_du_minimum<'a>(&self, m: &'a MinimumDeLAnnexe) -> R<Vec<&'a crate::source::Source>> {
        let imprime = match &m.montant {
            Some(montant) => self.montant_imprime(montant)?,
            None => None,
        };
        Ok(m.source.passages_de_la_grille(imprime.as_slice()))
    }

    /// LES ABATTEMENTS QUE LA PARTIE DONT LE MINIMUM `m` REPREND LE MONTANT FIXE A UNE CATEGORIE DE SALARIES
    /// (`Annexe::abattements`), dans cette grille ; aucun pour un montant ecrit.
    pub fn abattements_du(&self, m: &MinimumDeLAnnexe) -> impl Iterator<Item = &AbattementDUneCategorie> {
        let partie = m.montant.as_ref().and_then(MontantDuMinimum::partie);
        let annexe = partie.and_then(|p| self.annexes.as_ref().and_then(|a| a.get(p)));
        annexe.and_then(|a| a.abattements.as_ref()).into_iter().flatten()
    }

    /// L'ABATTEMENT QUI VAUT POUR LE SALARIE SUR LE MINIMUM `m` : le premier de ceux que sa partie fixe
    /// (`abattements_du`) dont la fiche du salarie remplit la condition (`salarie`, sur ses cases). Rien : aucun ne vaut
    /// pour lui (sa fiche ne dit pas la categorie, ou une autre), ou le minimum n'en a pas.
    pub fn abattement_pour(&self, m: &MinimumDeLAnnexe, salarie: SalarieLu) -> R<Option<&AbattementDUneCategorie>> {
        for a in self.abattements_du(m) {
            if salarie(Conditions { si_salarie: Some(&a.si_salarie), ..Conditions::default() })? {
                return Ok(Some(a));
            }
        }
        Ok(None)
    }

    /// LE MONTANT DU MINIMUM `m` POUR LE SALARIE (`montant_du`, parmi les `tarifs` du jour) : pour un salarie dont la
    /// fiche se lit (`salarie`), la ligne de grille qu'il reprend avec les majorations qui valent pour lui
    /// (`ligne_reprise`), moins l'abattement que sa partie fixe a la categorie dont il est (`abattement_pour`), rendu avec
    /// lui ; sans salarie (une carte qui n'en a pas, le detail de l'aide), le montant entier. Rien : il n'a pas de
    /// montant qui se lise.
    pub fn montant_pour(&self, m: &MinimumDeLAnnexe, salarie: Option<SalarieLu>, tarifs: Option<&crate::forme_bareme::Tarifs>) -> R<Option<(MontantUnitaire, Option<&AbattementDUneCategorie>)>> {
        let montant = match &m.montant {
            Some(MontantDuMinimum::DUneLigne(l)) => Some(self.ligne_reprise(l, salarie)?.0),
            _ => self.montant_du(m, tarifs)?,
        };
        let Some(montant) = montant else { return Ok(None) };
        let abattement = match salarie {
            Some(s) => self.abattement_pour(m, s)?,
            None => None,
        };
        Ok(Some(match abattement {
            Some(a) => (abattu(montant, Some(a.taux)), Some(a)),
            None => (montant, None),
        }))
    }

    /// LES MAJORATIONS QUI S'AJOUTENT AU MINIMUM `m` POUR LE SALARIE (`salarie`) : celles de la grille dont il reprend
    /// une ligne (`ligne_reprise`), par leur nom, que ce qu'il paie dit ; aucune pour un autre minimum, ou sans salarie.
    pub fn majorations_pour(&self, m: &MinimumDeLAnnexe, salarie: Option<SalarieLu>) -> R<Vec<String>> {
        match (&m.montant, salarie) {
            (Some(MontantDuMinimum::DUneLigne(l)), Some(_)) => Ok(self.ligne_reprise(l, salarie)?.1),
            _ => Ok(Vec::new()),
        }
    }

    /// LA GRILLE QUI PORTE LA LIGNE QU'UN MINIMUM REPREND (`l`), dans cette grille de la convention (la base, ou un
    /// accord) : la grille de ce nom, quand elle a cette ligne ; rien sinon. Une ligne que seule une grille porte ne vaut
    /// qu'aux jours ou cette grille lie la compagnie (`MinimumDeLAnnexe::peut_valoir`).
    pub fn grille_de_la_ligne(&self, l: &LigneReprise) -> Option<&Grille> {
        self.grilles.iter().flatten().find(|g| g.nom.as_str() == l.grille).filter(|g| g.classements().contains(&l.ligne.as_str()))
    }

    /// LE MONTANT DE LA LIGNE DE GRILLE QU'UN MINIMUM REPREND (`l`), pour le salarie `salarie` : la valeur de la ligne,
    /// majorations comprises (`Grille::lignes_pour`, le meme calcul que pour la grille qui vise une ligne de paie ; sans
    /// salarie, la valeur seule), ramenee a l'heure quand il le dit (`a_l_heure`), et ce qui l'a majoree. Une grille ou une
    /// ligne que la table n'a pas refuse (`livree`) : seul un minimum qui peut valoir dans cette grille se lit
    /// (`MinimumDeLAnnexe::peut_valoir`, `grille_de_la_ligne`).
    fn ligne_reprise(&self, l: &LigneReprise, salarie: Option<SalarieLu>) -> R<(MontantUnitaire, Vec<String>)> {
        let absente = || socle::echec::livree(&BASE, &format!("grilles.{}, la ligne {}", l.grille, l.ligne));
        let grille = self.grille_de_la_ligne(l).ok_or_else(absente)?;
        let (lignes, majorees) = grille.lignes_pour(salarie)?;
        let montant = lignes.iter().find(|x| x.cle == l.ligne.as_str()).ok_or_else(absente)?.montant;
        let majorees = majorees.into_iter().map(ToString::to_string).collect();
        if !l.a_l_heure {
            return Ok((montant, majorees));
        }
        let (horaire, _) = grille.a_l_heure(montant)?.ok_or_else(|| socle::echec::livree(&BASE, &format!("grilles.{}.heures", l.grille)))?;
        Ok((horaire, majorees))
    }

    /// LA PARTIE DE LA CONVENTION QUE LA FICHE ENTREPRISE DIT (`annexe` : sa case « Annexe de la convention »), quand la
    /// convention a cette partie (une annexe de la 3090) : celle qui vient seule dans l'aide, et la seule que
    /// l'avertissement lit. Rien : la fiche ne la dit pas, ou la convention n'a pas de partie a ce nom (la 1285, qui n'a
    /// pas d'annexes par activite) : toutes les parties qui nomment le metier valent.
    pub fn partie_de_l_entreprise(&self, annexe: Option<crate::fiche::AnnexeConvention>) -> Option<PartieDeLaConvention> {
        let p = PartieDeLaConvention::de_l_annexe(annexe?);
        self.annexes.as_ref().is_some_and(|a| a.contains_key(&p)).then_some(p)
    }

    /// LA PARTIE `p`, telle qu'une phrase la nomme : « annexe 1 » pour une annexe de la fiche Employeur, son libelle
    /// sinon (`Annexe::libelle`, « artistes dramatiques »). Une partie que la table n'a pas refuse : chaque releve ne
    /// nomme que les siennes (`table`).
    pub fn partie_dite(&self, p: &PartieDeLaConvention) -> R<String> {
        if let Some(a) = p.annexe() {
            return Ok(format!("annexe {}", a));
        }
        let annexe = self.annexes.as_ref().and_then(|a| a.get(p)).ok_or_else(|| socle::echec::livree(&BASE, &format!("annexes.{}", p)))?;
        Ok(annexe.libelle.clone())
    }
}

/// `montant` moins l'abattement `abattement` qu'un texte fixe sur lui, au centime vers zero comme tout minimum ramene a
/// une unite (aucun texte ne dit cet arrondi) ; sans abattement, lui.
fn abattu(montant: MontantUnitaire, abattement: Option<socle::grandeurs::Taux>) -> MontantUnitaire {
    match abattement {
        Some(a) => montant.fois_taux(socle::grandeurs::Taux::CENT_POUR_CENT - a).au_centime_vers_zero(),
        None => montant,
    }
}

impl MetierDansLaConvention {
    /// LA CONVENTION NE FIXE-T-ELLE RIEN AU METIER ? Chaque partie qui le nomme ne lui prevoit aucune rubrique
    /// (`MetierDansLAnnexe::rubriques`) : le texte le nomme sans lui fixer de minimum. Son aide le dit, rubrique de salaire
    /// par rubrique de salaire (« Il n'y a pas de minimum fixé par la convention pour ce métier. », route
    /// `convention-du-metier`) ; il n'a ni rubrique prevue ni pourcentage propose
    /// (`engagement::minima::rubriques_prevues`, `CeQueFixeAuMetier::pourcentages_proposes`), et ses lignes ne se
    /// comparent qu'aux planchers, comme celles d'un metier que rien ne releve (`engagement::minima::avertissements`).
    pub fn ne_fixe_rien(&self) -> bool {
        self.annexes.iter().all(|a| a.rubriques.is_empty())
    }

    /// LE RELEVE FIXE-T-IL UN MINIMUM A LA RUBRIQUE `code` DANS LA PARTIE `partie` ? Une partie qui ne le nomme pas, ou
    /// qui ne lui donne que des regles pour cette rubrique (l'accueil de l'annexe 1 de la 3090, titre IV), ne lui en
    /// fixe aucun, ni celle dont chaque minimum reprend une ligne que la grille du jour `grille` ne porte pas
    /// (`MinimumDeLAnnexe::existe_dans`) : le minimum que sa grille de fonctions lui donne y vaut (`engagement::minima`,
    /// `minimum_dans`).
    pub fn fixe_un_minimum(&self, partie: &PartieDeLaConvention, code: &crate::catalogue::RegleDeRubrique, grille: &Convention) -> bool {
        self.annexes.iter().filter(|a| a.annexe == *partie).filter_map(|a| a.rubrique(code)).any(|r| r.minima.iter().any(|m| m.existe_dans(grille)))
    }

    /// Les parties ou le metier se lit pour une compagnie de la partie `annexe` (`Convention::partie_de_l_entreprise`) : la
    /// sienne seule quand elle la dit (aucune quand sa partie ne nomme pas le metier), toutes celles qui le nomment quand
    /// elle ne la dit pas.
    pub fn annexes_de<'a>(&'a self, annexe: Option<&'a PartieDeLaConvention>) -> impl Iterator<Item = &'a MetierDansLAnnexe> {
        self.annexes.iter().filter(move |a| annexe.is_none_or(|x| *x == a.annexe))
    }

    /// Les rubriques que la convention prevoit pour le metier dans ces annexes (`annexes_de`), puis celles que ses clauses
    /// generales fixent a chaque personnel dont il est (`generales`), une fois chacune, dans l'ordre du releve.
    pub fn rubriques_de(&self, annexe: Option<&PartieDeLaConvention>) -> Vec<crate::catalogue::RegleDeRubrique> {
        let mut codes: Vec<crate::catalogue::RegleDeRubrique> = Vec::new();
        for code in self.annexes_de(annexe).flat_map(|a| &a.rubriques).map(|r| &r.rubrique).chain(self.generales.iter().map(|r| &r.rubrique)) {
            if !codes.contains(code) {
                codes.push(code.clone());
            }
        }
        codes
    }

    /// LES MEMES RUBRIQUES (`rubriques_de`), ETAGE PAR ETAGE (Leandre, 02/12/2026 : « Les plus cités pour le métier /
    /// catégorie / loi, et qui correspond au métier ») : celles que ces annexes fixent au metier, que son releve nomme
    /// pour lui (`MetierDansLAnnexe::rubriques`, sauf ce que seul un personnel y porte :
    /// `RubriqueDeLAnnexe::par_le_personnel_seul`) ; puis celles que ces annexes et les clauses generales fixent aux
    /// personnels qu'elles nomment, dont il est (`APersonnel::Nommes`) ; puis celles qu'elles fixent a tout le personnel
    /// (`APersonnel::ToutLePersonnel`). Chaque etage dans l'ordre du releve, l'annexe avant les clauses generales ; une
    /// rubrique une fois, a son premier etage.
    pub fn rubriques_par_etage(&self, annexe: Option<&PartieDeLaConvention>) -> Vec<crate::catalogue::RegleDeRubrique> {
        let nommes = |r: &RubriqueDUnPersonnel| matches!(r.pour, APersonnel::Nommes(_));
        let rubriques = || self.annexes_de(annexe).flat_map(|a| &a.rubriques);
        let du_metier = rubriques().filter(|r| !r.par_le_personnel_seul).map(|r| &r.rubrique);
        let de_l_annexe = |pour_des_nommes: bool| rubriques().filter(move |r| r.par_le_personnel_seul && r.du_personnel.iter().any(|p| nommes(p) == pour_des_nommes)).map(|r| &r.rubrique);
        let generales = |pour_des_nommes: bool| self.generales.iter().filter(move |r| nommes(r) == pour_des_nommes).map(|r| &r.rubrique);
        let etages = du_metier.chain(de_l_annexe(true)).chain(generales(true)).chain(de_l_annexe(false)).chain(generales(false));
        let mut codes: Vec<crate::catalogue::RegleDeRubrique> = Vec::new();
        for code in etages {
            if !codes.contains(code) {
                codes.push(code.clone());
            }
        }
        codes
    }

    /// Ce que ses clauses generales fixent a tout un personnel dont est le metier pour la rubrique `code` (`generales`),
    /// chacun avec les personnels qu'il vise.
    pub fn generales_de<'a>(&'a self, code: &'a crate::catalogue::RegleDeRubrique) -> impl Iterator<Item = &'a RubriqueDUnPersonnel> {
        self.generales.iter().filter(move |r| r.rubrique == *code)
    }

    /// LE POURCENTAGE QUE L'ANNEXE `a` du releve fixe a la rubrique `code`, au metier et a chaque personnel dont il est
    /// (`RubriqueDeLAnnexe::du_personnel`), avec ce que les clauses generales fixent a chaque personnel dont il est
    /// (`generales_de`) : celui que tous ces textes disent quand ils disent le meme (`un_seul_pourcentage`). Rien : aucun
    /// ne regle la rubrique, ou aucun n'en fixe un seul.
    pub fn pourcentage_dans(&self, a: &MetierDansLAnnexe, code: &crate::catalogue::RegleDeRubrique) -> Option<socle::grandeurs::Taux> {
        let de_l_annexe = a.rubrique(code).into_iter().flat_map(|r| r.pourcentage.iter().chain(r.du_personnel.iter().filter_map(|p| p.pourcentage.as_ref())));
        un_seul_pourcentage(de_l_annexe.chain(self.generales_de(code).filter_map(|r| r.pourcentage.as_ref())))
    }
}

impl MetierDansLAnnexe {
    /// Ce que l'annexe prevoit pour la rubrique `code`, ou rien.
    pub fn rubrique(&self, code: &crate::catalogue::RegleDeRubrique) -> Option<&RubriqueDeLAnnexe> {
        self.rubriques.iter().find(|r| r.rubrique == *code)
    }

    /// LES RUBRIQUES DE L'ANNEXE AUXQUELLES SE COMPARE UNE LIGNE de la rubrique `code`, saisie sur une carte comme
    /// imprimee sur une piece : celle de la ligne, et, pour une ligne payee a l'heure (l'unite de sa rubrique dans le
    /// `catalogue` du jour), chaque rubrique a l'heure que l'annexe regle au metier (Léandre, 10/12/2026, ticket #848 :
    /// « On a juste a comparer les heures et comparer au minimum par heure »). `unite` est l'unite du prix compare : un
    /// salaire au mois, ramene a l'heure, se compare aux minimums a l'heure de l'annexe, et, quand elle n'en fixe aucun
    /// (les artistes de la 1285 : « Minimum brut mensuel », KALIARTI000054981896), a son minimum au mois, ramene a
    /// l'heure lui aussi (`Convention::au_prix_compare`). Chaque rubrique vient avec son unite.
    pub fn rubriques_d_une_ligne<'a>(
        &'a self,
        code: &'a crate::catalogue::RegleDeRubrique,
        unite: crate::catalogue::Unite,
        catalogue: &'a [crate::catalogue::Rubrique],
    ) -> impl Iterator<Item = (&'a RubriqueDeLAnnexe, crate::catalogue::Unite)> {
        use crate::catalogue::Unite;
        let unite_de = move |regle: &crate::catalogue::RegleDeRubrique| catalogue.iter().find(|r| r.regle() == *regle).map(|r| r.unite);
        let a_l_heure = unite == Unite::Heure;
        let ramenee = a_l_heure && unite_de(code) != Some(Unite::Heure);
        let en_heures = self.rubriques.iter().any(|r| !r.minima.is_empty() && unite_de(&r.rubrique) == Some(Unite::Heure));
        self.rubriques.iter().filter_map(move |r| {
            let sienne = unite_de(&r.rubrique)?;
            let comparee = match ramenee {
                true if en_heures => sienne == Unite::Heure,
                true => r.rubrique == *code,
                false => r.rubrique == *code || (a_l_heure && sienne == Unite::Heure),
            };
            comparee.then_some((r, sienne))
        })
    }

    /// Les minimums de journee de l'annexe qui paient exactement ces cachets d'un jour (`JourneeEnCachets::paie`) et
    /// qui peuvent valoir pour ce que le salarie compte dans le mois et ce que sa fiche dit
    /// (`MinimumDeLAnnexe::peut_valoir`, dans la convention `c`), chacun avec la rubrique sous laquelle il s'ecrit.
    pub fn journees_qui_peuvent_valoir<'a>(
        &'a self,
        cachets: &'a BTreeMap<crate::catalogue::RegleDeRubrique, Cachets>,
        compte: Option<&CompteDuMois>,
        fiche: Option<FicheLue<'a>>,
        c: &Convention,
    ) -> impl Iterator<Item = (&'a RubriqueDeLAnnexe, &'a MinimumDeLAnnexe)> {
        let compte = compte.copied();
        let siennes: Vec<(&'a RubriqueDeLAnnexe, &'a MinimumDeLAnnexe)> = self
            .rubriques
            .iter()
            .flat_map(|r| r.minima.iter().map(move |m| (r, m)))
            .filter(|(_, m)| m.journee.as_ref().is_some_and(|j| j.paie(cachets)) && m.peut_valoir(compte.as_ref(), fiche, c))
            .collect();
        siennes.into_iter()
    }

    /// LE MINIMUM DE JOURNEE LE PLUS BAS que l'annexe fixe a ces cachets d'un jour (`journees_qui_peuvent_valoir` : le
    /// palier y compte comme pour un cachet), son montant pour le salarie (`Convention::montant_pour` : l'abattement de
    /// sa categorie, comme pour un cachet) et la rubrique sous laquelle il s'ecrit ; rien quand aucun ne vaut, ou quand
    /// l'un de ceux qui peuvent valoir n'a pas de montant qui se lise (`journee_sans_montant_qui_peut_valoir`) : le plus
    /// bas ne se sait pas ; et aucun taux quand le palier de l'un ne se compte pas : comme
    /// `RubriqueDeLAnnexe::minimum_pour` (`LePlusBas`).
    #[allow(clippy::type_complexity)]
    pub fn journee_pour<'a, 'c>(
        &'a self,
        cachets: &'a BTreeMap<crate::catalogue::RegleDeRubrique, Cachets>,
        compte: Option<&CompteDuMois>,
        fiche: Option<FicheLue<'a>>,
        c: &'c Convention,
        salarie: Option<SalarieLu>,
        tarifs: Option<&crate::forme_bareme::Tarifs>,
    ) -> R<LePlusBas<'a, (&'a RubriqueDeLAnnexe, &'a MinimumDeLAnnexe, MontantUnitaire, Option<&'c AbattementDUneCategorie>)>> {
        if let Some((_, m)) = self.journees_qui_peuvent_valoir(cachets, compte, fiche, c).find(|(_, m)| m.selon_le_palier(compte) == SelonLePalier::NeSeComptePas) {
            return Ok(LePlusBas::NeSeComptePas(m));
        }
        let mut le_plus_bas: Option<(&RubriqueDeLAnnexe, &MinimumDeLAnnexe, MontantUnitaire, Option<&AbattementDUneCategorie>)> = None;
        for (r, m) in self.journees_qui_peuvent_valoir(cachets, compte, fiche, c) {
            let Some((montant, abattement)) = c.montant_pour(m, salarie, tarifs)? else { return Ok(LePlusBas::Aucun) };
            if le_plus_bas.is_none_or(|(_, _, x, _)| montant < x) {
                le_plus_bas = Some((r, m, montant, abattement));
            }
        }
        // Aucun minimum ne peut valoir : la convention n'en fixe pas pour ces cachets.
        Ok(match le_plus_bas {
            Some(v) => LePlusBas::Vaut(v),
            None => LePlusBas::Aucun,
        })
    }

    /// Le premier des minimums de journee qui peuvent valoir pour ces cachets d'un jour (`journees_qui_peuvent_valoir`)
    /// et qui n'ont pas de montant qui se lise dans la convention `c` (`Convention::montant_du`, parmi les `tarifs` du
    /// jour) ; ou rien.
    pub fn journee_sans_montant_qui_peut_valoir<'a>(
        &'a self,
        cachets: &'a BTreeMap<crate::catalogue::RegleDeRubrique, Cachets>,
        compte: Option<&CompteDuMois>,
        fiche: Option<FicheLue<'a>>,
        c: &Convention,
        tarifs: Option<&crate::forme_bareme::Tarifs>,
    ) -> R<Option<&'a MinimumDeLAnnexe>> {
        for (_, m) in self.journees_qui_peuvent_valoir(cachets, compte, fiche, c) {
            if c.montant_du(m, tarifs)?.is_none() {
                return Ok(Some(m));
            }
        }
        Ok(None)
    }
}

/// CE QUE LA FICHE DU SALARIE DIT DE CE QU'UN MINIMUM ATTEND D'ELLE (`SiSalarie::dite`, sur ses cases que la grille
/// trouvee ouvre) : ce par quoi un minimum peut valoir pour lui (`MinimumDeLAnnexe::peut_valoir`). Aucune : la fiche
/// ne se lit pas (une carte sans salarie, le plancher des cachets) et chaque minimum peut valoir.
pub type FicheLue<'a> = &'a dyn Fn(&SiSalarie) -> Option<bool>;

impl MinimumDeLAnnexe {
    /// LE MINIMUM PEUT-IL VALOIR pour ce que le salarie compte dans le mois (`compte`) et pour ce que sa fiche dit
    /// (`fiche`) ? Sans palier, toujours ; son palier, quand ce que le salarie compte est entre ses bornes
    /// (`selon_le_palier`) ; un palier qui ne se compte pas (sans compte : une carte sans salarie, un mois qui ne se lit
    /// pas ; des bornes qui comptent ce que le logiciel ne compte pas ; les heures d'un contrat qui ne les dit pas) peut
    /// valoir. Et ce qu'il attend de la fiche (`si_salarie`), tant qu'elle ne dit pas autre chose : une case vide, ou pas
    /// de fiche, le laissent valoir. Un minimum qui reprend la ligne d'une grille de la convention `c` (`LigneReprise`)
    /// ne vaut qu'aux jours ou `c` est la grille qui lie la compagnie (`grille_au`) et a cette ligne
    /// (`Convention::grille_de_la_ligne`) : une ligne que seule une autre grille porte (la base, ou un accord qui la cree
    /// ou la renomme) ne vaut pas ce jour-la, et rien ne se refuse. Il ne vaut aussi que pour la population que vise
    /// cette grille (`Grille::population` : la grille des CDD d'usage pour un engagement paye a l'activite, celle des
    /// permanents pour un engagement au mois), comme la grille elle-meme ; une carte que rien ne compte (l'aide sans
    /// salarie) le laisse valoir pour toute population.
    pub fn peut_valoir(&self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue>, c: &Convention) -> bool {
        let par_la_fiche = self.si_salarie.as_ref().is_none_or(|si| fiche.is_none_or(|f| f(si) != Some(false)));
        let par_la_ligne = match &self.montant {
            Some(MontantDuMinimum::DUneLigne(l)) => match c.grille_de_la_ligne(l) {
                Some(g) => compte.is_none_or(|x| g.population.is_none_or(|p| p == x.population)),
                None => false,
            },
            _ => true,
        };
        par_la_fiche && par_la_ligne && self.selon_le_palier(compte) != SelonLePalier::NeVautPas
    }

    /// EXISTE-T-IL DANS LA GRILLE `c` ? Un minimum qui reprend une ligne n'existe qu'aux jours de la grille qui la porte
    /// (`Convention::grille_de_la_ligne`) ; un autre, toujours.
    pub fn existe_dans(&self, c: &Convention) -> bool {
        match &self.montant {
            Some(MontantDuMinimum::DUneLigne(l)) => c.grille_de_la_ligne(l).is_some(),
            _ => true,
        }
    }

    /// CE QUE SON PALIER DIT DE CE QUE LE SALARIE COMPTE (`compte`) : sans palier, ou sans compte, ou des bornes qui
    /// comptent ce que le logiciel ne compte pas, il vaut ; ses representations du mois, ou les heures par semaine du
    /// contrat, entre ses bornes ou non (`BornesDuPalier::contient`) ; les heures d'un contrat qui ne les dit pas
    /// (`HeuresDuContrat::NonDites`), ou sans compte (une carte sans salarie), il ne se compte pas : aucun taux ne se
    /// choisit pour un contrat dont on ne sait pas les heures.
    fn selon_le_palier(&self, compte: Option<&CompteDuMois>) -> SelonLePalier {
        let dans = |oui: bool| if oui { SelonLePalier::Vaut } else { SelonLePalier::NeVautPas };
        match (self.palier, compte) {
            (Some(PalierDuMinimum::HeuresParSemaineDuContrat(b)), Some(c)) => match c.heures_du_contrat {
                HeuresDuContrat::ParSemaine(h) => dans(b.contient(h)),
                HeuresDuContrat::NonDites => SelonLePalier::NeSeComptePas,
            },
            (Some(PalierDuMinimum::HeuresParSemaineDuContrat(_)), None) => SelonLePalier::NeSeComptePas,
            (None, _) | (Some(_), None) | (Some(PalierDuMinimum::NonCompte(_)), _) => SelonLePalier::Vaut,
            (Some(PalierDuMinimum::RepresentationsDuMois(b)), Some(c)) => dans(b.contient(c.representations)),
        }
    }
}

impl RubriqueDeLAnnexe {
    /// Ses regles, celles que l'annexe fixe au metier puis celles qu'elle fixe a chaque personnel dont il est
    /// (`du_personnel`).
    pub fn toutes_les_regles(&self) -> impl Iterator<Item = &RegleDeLAnnexe> {
        self.regles.iter().chain(self.du_personnel.iter().flat_map(|p| &p.regles))
    }

    /// SES MINIMUMS DEPENDENT-ILS DES REPRESENTATIONS DU SALARIE DANS LE MOIS ? L'un d'eux a un palier qui les compte
    /// (`CeQueComptentLesPaliers::RepresentationsDuMois`).
    pub fn compte_les_representations(&self) -> bool {
        self.minima.iter().any(|m| m.palier.is_some_and(|p| p.comptent() == CeQueComptentLesPaliers::RepresentationsDuMois))
    }

    /// LE PREMIER DE SES MINIMUMS D'UNE UNITE dont le palier ne se compte pas pour ce que le salarie compte (`compte` : les
    /// heures par semaine d'un contrat qui ne les dit pas, `HeuresDuContrat::NonDites`), parmi ceux que sa fiche laisse
    /// valoir (`fiche`), dans la convention `c` ; ou rien. Tant qu'il y en a un, le plus bas ne se sait pas
    /// (`minimum_pour` n'en choisit aucun), et qui compare le dit (`engagement::minima`, l'avertissement).
    pub fn palier_qui_ne_se_compte_pas<'a>(&'a self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue<'a>>, c: &Convention) -> Option<&'a MinimumDeLAnnexe> {
        self.minima_qui_peuvent_valoir(compte, fiche, c).find(|m| m.selon_le_palier(compte) == SelonLePalier::NeSeComptePas)
    }

    /// Les minimums d'une unite de la rubrique (non ceux d'une journee en plusieurs cachets, `MinimumDeLAnnexe::journee`,
    /// qui ne valent pour aucun cachet seul) qui peuvent valoir pour ce que le salarie compte dans le mois et pour ce que
    /// sa fiche dit, dans la convention `c` (`MinimumDeLAnnexe::peut_valoir`).
    pub fn minima_qui_peuvent_valoir<'a>(&'a self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue<'a>>, c: &Convention) -> impl Iterator<Item = &'a MinimumDeLAnnexe> {
        let compte = compte.copied();
        let siens: Vec<&'a MinimumDeLAnnexe> = self.minima.iter().filter(|m| m.journee.is_none() && m.peut_valoir(compte.as_ref(), fiche, c)).collect();
        siens.into_iter()
    }

    /// LE MINIMUM LE PLUS BAS que l'annexe fixe a une unite de la rubrique pour ce que le salarie compte dans le mois
    /// (`compte`) et ce que sa fiche dit (`fiche` ; `minima_qui_peuvent_valoir`) (toute inconnue tire vers le bas : la
    /// salle, la formation, la duree de l'engagement, ce que les paliers comptent sans que le logiciel le compte, une case
    /// de la fiche vide), et son montant dans la convention `c`
    /// (`Convention::montant_du`, le tarif qu'il reprend dans les `tarifs` du jour) (`LePlusBas::Vaut`) ; `Aucun` quand
    /// aucun ne vaut, ou quand l'un de ceux qui peuvent valoir n'a pas de montant qui se lise
    /// (`sans_montant_qui_peut_valoir`) : le plus bas ne se sait pas, et rien ne s'annonce ni ne se compare plus haut que
    /// lui ; `NeSeComptePas` quand le palier de l'un ne se compte pas (`palier_qui_ne_se_compte_pas`) : aucun taux ne se
    /// choisit. Chaque montant est celui du salarie (`Convention::montant_pour` : avec les majorations de la ligne de
    /// grille reprise et moins l'abattement de sa categorie quand `salarie` le lit, l'avertissement), rendu avec
    /// l'abattement.
    #[allow(clippy::type_complexity)]
    pub fn minimum_pour<'a, 'c>(
        &'a self,
        compte: Option<&CompteDuMois>,
        fiche: Option<FicheLue<'a>>,
        c: &'c Convention,
        salarie: Option<SalarieLu>,
        tarifs: Option<&crate::forme_bareme::Tarifs>,
    ) -> R<LePlusBas<'a, (&'a MinimumDeLAnnexe, MontantUnitaire, Option<&'c AbattementDUneCategorie>)>> {
        if let Some(m) = self.palier_qui_ne_se_compte_pas(compte, fiche, c) {
            return Ok(LePlusBas::NeSeComptePas(m));
        }
        let mut le_plus_bas: Option<(&'a MinimumDeLAnnexe, MontantUnitaire, Option<&'c AbattementDUneCategorie>)> = None;
        for m in self.minima_qui_peuvent_valoir(compte, fiche, c) {
            let Some((montant, abattement)) = c.montant_pour(m, salarie, tarifs)? else { return Ok(LePlusBas::Aucun) };
            if le_plus_bas.is_none_or(|(_, x, _)| montant < x) {
                le_plus_bas = Some((m, montant, abattement));
            }
        }
        // Aucun minimum ne peut valoir : la convention n'en fixe pas pour ces cachets.
        Ok(match le_plus_bas {
            Some(v) => LePlusBas::Vaut(v),
            None => LePlusBas::Aucun,
        })
    }

    /// Le premier des minimums qui peuvent valoir pour ce que le salarie compte dans le mois (`compte`) et ce que sa
    /// fiche dit (`fiche`), et qui n'ont pas de montant qui se lise dans la convention `c` (`Convention::montant_du`,
    /// dans les `tarifs` du jour) : le texte le nomme sans montant, ou le logiciel n'a pas ce jour-la le tarif qu'il
    /// reprend ; ou rien.
    pub fn sans_montant_qui_peut_valoir<'a>(&'a self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue<'a>>, c: &Convention, tarifs: Option<&crate::forme_bareme::Tarifs>) -> R<Option<&'a MinimumDeLAnnexe>> {
        for m in self.minima_qui_peuvent_valoir(compte, fiche, c) {
            if c.montant_du(m, tarifs)?.is_none() {
                return Ok(Some(m));
            }
        }
        Ok(None)
    }
}

socle::noms_fermes! {
    /// LA PERIODE SUR LAQUELLE LES PALIERS D'UNE GRILLE DE CACHETS COMPTENT LES REPRESENTATIONS (`periode`) : le mois de
    /// paie (annexe 4 de la 3090), ou trois mois (annexe 1, theatre).
    PeriodeDesPaliers, "Période des paliers" {
        Mois = "mois",
        Trimestre = "trimestre",
    }
}

impl PeriodeDesPaliers {
    /// Ce qu'elle dit apres le nombre de representations, en mots.
    pub fn dite(self) -> &'static str {
        match self {
            PeriodeDesPaliers::Mois => "dans le mois",
            PeriodeDesPaliers::Trimestre => "sur 3 mois",
        }
    }
}

socle::noms_fermes! {
    /// LA JAUGE DE LA SALLE QU'UNE GRILLE DE CACHETS VISE (`jauge`), telle que la table l'ecrit.
    JaugeDeLaGrille, "Jauge de la grille" {
        JusquA200 = "<= 200 places",
        AuPlus300 = "<= 300 places",
        MoinsDe300 = "< 300 places",
        De301A600 = "301 à 600 places",
        PlusDe600 = "> 600 places",
        AutresSalles = "autres salles",
    }
}

impl JaugeDeLaGrille {
    /// Elle, en mots, comme le libelle de sa grille la dit.
    pub fn dite(self) -> &'static str {
        match self {
            JaugeDeLaGrille::JusquA200 => "salle jusqu'à 200 places",
            JaugeDeLaGrille::AuPlus300 => "salle de 300 places au plus",
            JaugeDeLaGrille::MoinsDe300 => "salle de moins de 300 places",
            JaugeDeLaGrille::De301A600 => "salle de 301 à 600 places",
            JaugeDeLaGrille::PlusDe600 => "salle de plus de 600 places",
            JaugeDeLaGrille::AutresSalles => "autres salles",
        }
    }
}

forme_notee! {
    /// UNE PARTIE D'UNE CONVENTION (`PartieDeLaConvention`) : une annexe de la 3090, un titre ou une grille de salaires de
    /// la 1285 ; son nom (`libelle`) et le passage qui la pose (`source`), ses cachets d'artistes, sa repetition, les
    /// montants qu'elle fixe a plusieurs metiers sans palier, les abattements que son texte fixe a une categorie de
    /// salaries sur toute sa grille, ce qu'elle fixe a tout un personnel, et la grille de ses techniciens par niveau de la
    /// grille de fonctions, quand elle en a une qui va par niveau (`Convention::releve_du_metier`) ; une grille qui va par
    /// fonction se releve metier par metier (`metiers`). Dans un accord de salaires, elle ne porte que les montants (et
    /// les abattements) qu'il fixe.
    pub struct Annexe {
        pub libelle: String,
        pub cachets: Option<BTreeMap<CleDeGrille, GrilleDeCachets>>,
        pub repetition: Option<RepetitionDeLAnnexe>,
        pub montants: Option<BTreeMap<CleDeGrille, MontantDeLAnnexe>>,
        /// Les abattements que son texte fixe a une categorie de salaries sur chaque montant de sa grille
        /// (`AbattementDUneCategorie`), une fois. Absente : aucun ; une liste vide se refuse (`abattements_ecrits`).
        #[serde(default, deserialize_with = "abattements_ecrits")]
        pub abattements: Option<Vec<AbattementDUneCategorie>>,
        pub techniciens: Option<ParNiveau<NiveauDeLaGrille>>,
        /// SA GRILLE PAR CLASSEMENT : ce qu'elle fixe a un metier selon le classement que le catalogue lui donne dans la
        /// convention (`emplois::Metier::cle_par_classement`, le groupe d'un emploi autre qu'artistique de la CCNEAC, XI.3,
        /// KALIARTI000046655294), un classement par cle, dans la forme d'une grille par niveau (`NiveauDeLaGrille`) : ce
        /// que la convention fixe a un metier de ce classement en est fait (`Convention::releve_du_metier`). Absente :
        /// elle ne range pas ses metiers par classement.
        pub par_classement: Option<BTreeMap<CleDeGrille, NiveauDeLaGrille>>,
        /// Ce qu'elle fixe a tout un personnel (`RubriqueDUnPersonnel`), que le releve d'un metier de ce personnel porte
        /// dans cette annexe.
        pub a_tout_un_personnel: Option<Vec<RubriqueDUnPersonnel>>,
        /// Les genres de spectacle qu'elle regle a part (`GenreDeLAnnexe`), chacun avec ce qu'elle fixe a tout un
        /// personnel de ce genre. Absente : elle n'en regle aucun ; une liste vide se refuse (`genres_ecrits`).
        #[serde(default, deserialize_with = "genres_ecrits")]
        pub genres: Option<Vec<GenreDeLAnnexe>>,
        /// Ce qu'elle fixe a tout un personnel dans plusieurs de ses genres par la meme phrase (`RubriqueDeGenres`),
        /// chaque regle une fois, avec la citation de chaque genre. Absente : rien de tel ; une liste vide se refuse
        /// (`a_des_genres_ecrits`).
        #[serde(default, deserialize_with = "a_des_genres_ecrits")]
        pub a_des_genres: Option<Vec<RubriqueDeGenres>>,
    }
}

/// UNE LISTE D'UNE ANNEXE QUI NE S'ECRIT QUE PLEINE : absente ou `null`, aucune ; une liste, un element au moins (`faute`
/// dit pourquoi une liste vide se refuse).
fn une_au_moins<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D, faute: &str) -> Result<Option<Vec<T>>, D::Error> {
    match Option::<Vec<T>>::deserialize(d)? {
        Some(l) if l.is_empty() => Err(serde::de::Error::custom(faute)),
        lus => Ok(lus),
    }
}

/// La lecture des genres d'une annexe (`Annexe::genres`) : un genre au moins (une annexe qui n'en regle aucun ne les
/// ecrit pas).
fn genres_ecrits<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<GenreDeLAnnexe>>, D::Error> {
    une_au_moins(d, "`genres` nomme un genre au moins ; une annexe qui n'en règle aucun ne l'écrit pas")
}

/// La lecture de ce qu'une annexe fixe dans plusieurs genres par la meme phrase (`Annexe::a_des_genres`) : une rubrique
/// au moins (une annexe qui n'en a aucune ne l'ecrit pas).
fn a_des_genres_ecrits<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<RubriqueDeGenres>>, D::Error> {
    une_au_moins(d, "`a_des_genres` nomme une rubrique au moins ; une annexe qui n'en a aucune ne l'écrit pas")
}

/// La lecture des abattements d'une partie (`Annexe::abattements`) : un au moins (une partie qui n'en fixe aucun ne les
/// ecrit pas).
fn abattements_ecrits<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<AbattementDUneCategorie>>, D::Error> {
    une_au_moins(d, "`abattements` nomme un abattement au moins ; une partie qui n'en fixe aucun ne l'écrit pas")
}

/// UN ABATTEMENT QU'UN TEXTE FIXE A UNE CATEGORIE DE SALARIES sur chaque montant de la grille d'une partie
/// (`Annexe::abattements`), ecrit une fois, au niveau du texte qui le fixe : a qui, en peu de mots (`quoi`, « artiste
/// stagiaire de 1re année »), ce que la fiche du salarie en dit (`si_salarie`, les cases qui disent la categorie), le
/// taux de l'abattement (`taux`, en pourcent) et le passage qui le fixe (`source`). Un minimum qui reprend un montant de
/// la partie (`MontantDuMinimum::partie`) en est abattu pour un salarie de la categorie, et pour lui seul
/// (`Convention::abattement_pour`) : l'avertissement de minimum le lit ; l'aide d'une ligne le dit une fois, sous les
/// minimums. (Les formes de la part d'un cachet, `CachetRepris::part`, et de l'abattement d'une repetition,
/// `RepetitionReprise::abattement`, s'ecrivent sous chaque minimum et valent pour tous : aucune ne dit une categorie.)
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbattementDUneCategorie {
    pub quoi: String,
    pub si_salarie: SiSalarie,
    pub taux: socle::grandeurs::Taux,
    pub source: crate::source::Fondement,
}

/// La lecture des regles qu'une annexe fixe a un metier (`RubriqueDeLAnnexe::regles`) : absentes ou `null`, aucune ;
/// une liste, une regle au moins (une rubrique sans regle ne les ecrit pas).
fn regles_ecrites<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<RegleDeLAnnexe>, D::Error> {
    match Option::<Vec<RegleDeLAnnexe>>::deserialize(d)? {
        Some(r) if r.is_empty() => Err(serde::de::Error::custom("`regles` nomme une règle au moins ; une rubrique sans règle ne l'écrit pas")),
        Some(r) => Ok(r),
        None => Ok(Vec::new()),
    }
}

/// UN MONTANT QUE L'ANNEXE FIXE A PLUSIEURS METIERS, sans palier (l'indemnite vestimentaire par representation et par
/// costume fourni) : ce qu'il paie (`libelle`, avec son texte) et son montant ; ecrit une fois, les minimums de ces
/// metiers le reprennent (`MontantRepris`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MontantDeLAnnexe {
    pub libelle: String,
    /// `null` : le texte de cette grille le nomme sans montant qui se lise, ce que `note` dit.
    pub montant: Option<MontantUnitaire>,
    pub note: Option<String>,
}

forme_notee! {
    /// Les clauses communes de la 3090 : les montants de leur grille technique, que cette grille par niveau reprend
    /// (absente d'un accord de salaires, qui ne porte que les montants), et la grille mensuelle des administratifs.
    pub struct ClausesCommunes {
        pub montants: BTreeMap<CleDeGrille, MontantDeLAnnexe>,
        pub techniciens: Option<ParNiveau<NiveauDeLaGrille>>,
        pub administratifs_mensuel_echelons: ParNiveau<Vec<MontantUnitaire>>,
    }
}

/// CE QU'UNE GRILLE PAR NIVEAU FIXE A UN NIVEAU de la grille de fonctions (`techniciens` des clauses communes ou d'une
/// annexe) : le nom que le texte donne au niveau (« Agents de maîtrise »), et chaque rubrique qu'il paie, dans la forme
/// d'un releve (`RubriqueDeLAnnexe` : ses minimums, chacun ce qu'il paie et son passage) ; ce que la convention fixe a
/// un metier de ce niveau en est fait (`Convention::releve_du_metier`).
///
/// Ce qu'une grille par niveau fixe à un niveau de la grille de fonctions : `techniciens` des clauses communes et d'une
/// annexe : le nom que le texte donne au niveau, et ses rubriques dans la forme d'un relevé), ou une grille par
/// classement d'une partie à un classement du catalogue (`Annexe::par_classement`,
/// `emplois::Metier::cle_par_classement` : le groupe d'un emploi autre qu'artistique de la CCNEAC) ; ce que la
/// convention fixe à un métier en est fait, annexe par annexe, avec ce que ses relevés nomment
/// (`Convention::releve_du_metier` : la grille de l'annexe là où elle nomme la fonction, le niveau ou le classement,
/// les clauses communes ailleurs.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NiveauDeLaGrille {
    pub nom: String,
    pub rubriques: Vec<RubriqueDeLAnnexe>,
}

/// UNE VALEUR PAR NIVEAU DE LA 3090 (`classification_3090.niveau` d'un metier), et ses notes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "T: Deserialize<'de>"))]
pub struct ParNiveau<T> {
    pub cadre_groupe_1: Option<T>,
    pub cadre_groupe_2: Option<T>,
    pub cadre_groupe_3: Option<T>,
    pub agent_de_maitrise: Option<T>,
    pub employe_qualifie_1: Option<T>,
    pub employe_qualifie_2: Option<T>,
    pub employe: Option<T>,
    pub quoi: Option<String>,
    pub note: Option<String>,
    pub source: Option<crate::source::Fondement>,
}

impl<T> ParNiveau<T> {
    /// La valeur du niveau `niveau`, si la grille en a une.
    pub fn du_niveau(&self, niveau: &CleDeGrille) -> Option<&T> {
        const NIVEAUX: [CleDeGrille; 7] = [
            CleDeGrille::du_moteur("cadre_groupe_1"),
            CleDeGrille::du_moteur("cadre_groupe_2"),
            CleDeGrille::du_moteur("cadre_groupe_3"),
            CleDeGrille::du_moteur("agent_de_maitrise"),
            CleDeGrille::du_moteur("employe_qualifie_1"),
            CleDeGrille::du_moteur("employe_qualifie_2"),
            CleDeGrille::du_moteur("employe"),
        ];
        let valeurs = [
            &self.cadre_groupe_1,
            &self.cadre_groupe_2,
            &self.cadre_groupe_3,
            &self.agent_de_maitrise,
            &self.employe_qualifie_1,
            &self.employe_qualifie_2,
            &self.employe,
        ];
        NIVEAUX.iter().zip(valeurs).find(|(n, _)| *n == niveau).and_then(|(_, v)| v.as_ref())
    }

    /// Les niveaux que la grille porte, chacun avec sa valeur, dans l'ordre de la grille (du plus haut au plus bas).
    pub fn par_niveau(&self) -> impl Iterator<Item = (CleDeGrille, &T)> {
        ["cadre_groupe_1", "cadre_groupe_2", "cadre_groupe_3", "agent_de_maitrise", "employe_qualifie_1", "employe_qualifie_2", "employe"]
            .into_iter()
            .filter_map(move |n| self.du_niveau(&CleDeGrille::du_moteur(n)).map(|v| (CleDeGrille::du_moteur(n), v)))
    }

    /// Les valeurs de la grille, niveau par niveau.
    pub fn niveaux(&self) -> impl Iterator<Item = &T> {
        [&self.cadre_groupe_1, &self.cadre_groupe_2, &self.cadre_groupe_3, &self.agent_de_maitrise, &self.employe_qualifie_1, &self.employe_qualifie_2, &self.employe].into_iter().flatten()
    }
}

forme_notee! {
    /// La grille des cachets d'un emploi : ses paliers sur le nombre de representations, et sa jauge quand elle en depend.
    pub struct GrilleDeCachets {
        pub libelle: String,
        pub periode: Option<PeriodeDesPaliers>,
        pub jauge: Option<JaugeDeLaGrille>,
        pub paliers: Vec<Palier>,
        /// Les montants des autres jauges, pour memoire : le metier pointe la grille de la plus basse.
        pub autres_jauges: Option<BTreeMap<JaugeDeLaGrille, Vec<MontantUnitaire>>>,
    }
}

/// Un palier : le cachet jusqu'a `jusqu_a` representations, des cachets (`None` : au-dela).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palier {
    pub jusqu_a: Option<Cachets>,
    pub montant: MontantUnitaire,
}

forme_notee! {
    /// La repetition qu'une annexe de la 3090 fixe a ses artistes : le cachet de repetition, le taux horaire, le service
    /// isole, ecrits une fois, que les minimums releves pour ses metiers reprennent (`RepetitionReprise`). Seul un metier
    /// releve s'y compare : un metier que la table ne releve pas n'a ni l'aide ni le minimum d'une repetition ; un cachet
    /// qu'elle ne lui fixe pas se compare au plancher des cachets de la convention
    /// (`engagement::minima::plancher_des_cachets`), et le SMIC ne se compare qu'aux heures reellement faites
    /// (`engagement::minima::sous_le_smic` saute un cachet, dont les heures sont au forfait).
    pub struct RepetitionDeLAnnexe {
        pub cachet: Option<MontantUnitaire>,
        pub heure: Option<MontantUnitaire>,
        pub service_isole: Option<MontantUnitaire>,
    }
}

regles! {
    /// LA GRILLE DE LA 2642 : le minimum de chaque fonction, tel que la derniere grille chiffree l'ecrit, et ce qui l'a
    /// revalorise depuis, dans l'ordre du temps. Aucun texte n'ecrit la grille du jour : elle se calcule (`GrilleRevalorisee::la_semaine`,
    /// `GrilleRevalorisee::le_mois`), chaque revalorisation sur le montant exact qui la precede.
    pub struct GrilleRevalorisee {
        pub lignes: ParLigne<FonctionRevalorisee>,
        /// Les CDDU de categorie B, dans tout programme.
        pub cddu: Vec<Revalorisation>,
        /// Ce qui s'y ajoute pour les fonctions propres a la fiction, au flux, et pour tout autre genre.
        pub fiction: Vec<Revalorisation>,
        pub flux: Vec<Revalorisation>,
        pub autre: Vec<Revalorisation>,
        /// Les permanents : CDI, et CDD de droit commun.
        pub cdi: Vec<Revalorisation>,
    }
}

regles! {
    /// Une fonction de la 2642 : la semaine de 35 h d'un CDDU, le mois d'un permanent, et les listes des fonctions propres a la
    /// fiction et au flux ou elle est.
    pub struct FonctionRevalorisee {
        pub cddu: Option<MontantDeLaGrille>,
        pub fiction: Option<crate::source::Fondement>,
        pub flux: Option<crate::source::Fondement>,
        pub cdi: Option<MontantDeLaGrille>,
    }
}

regles! {
    /// UNE REVALORISATION : le jour ou elle prend effet, et son taux, un seul ou un par tranche de salaire.
    pub struct Revalorisation {
        pub depuis: DepuisLe,
        pub taux: Vec<TauxDUneTranche>,
    }
}

regle! {
    /// Le jour ou une clause prend effet.
    pub struct DepuisLe {
        pub jour: Jour,
    }
}

regle! {
    /// Le taux des salaires d'une tranche (aucune : de tous), et le salaire qu'il assure au moins.
    pub struct TauxDUneTranche {
        pub salaire: Option<Borne<MontantUnitaire>>,
        pub taux: Taux,
        pub au_moins: Option<MontantUnitaire>,
    }
}

impl Revalorisation {
    /// Le taux de la tranche qui retient `montant` ; aucun : elle ne le revalorise pas.
    fn la_tranche(&self, montant: MontantUnitaire) -> Option<&TauxDUneTranche> {
        self.taux.iter().find(|t| t.salaire.is_none_or(|b| b.retient(montant)))
    }
}

impl TauxDUneTranche {
    /// `montant` revalorise, exact.
    fn de(&self, montant: MontantUnitaire) -> MontantUnitaire {
        let revalorise = montant + montant.fois_taux(self.taux);
        match self.au_moins {
            Some(plancher) if revalorise < plancher => plancher,
            _ => revalorise,
        }
    }
}

/// Le montant d'une grille au jour de la paie, et les textes qui le disent.
pub struct MontantDuJour<'a> {
    pub montant: MontantUnitaire,
    pub textes: Vec<&'a crate::source::Fondement>,
}

impl GrilleRevalorisee {
    pub fn connait(&self, fonction: &CleDeGrille) -> bool {
        self.lignes.la_ligne(fonction.as_str()).is_some()
    }

    fn revalorise<'r>(ligne: &'r MontantDeLaGrille, liste: Option<&'r crate::source::Fondement>, jour: Jour, toutes: impl Iterator<Item = &'r Revalorisation>) -> MontantDuJour<'r> {
        let mut montant = ligne.montant.montant();
        let mut textes: Vec<&crate::source::Fondement> = std::iter::once(&ligne.source).chain(liste).collect();
        for r in toutes.filter(|r| r.depuis.jour <= jour) {
            if let Some(taux) = r.la_tranche(montant) {
                montant = taux.de(montant);
                textes.push(&taux.source);
            }
        }
        MontantDuJour { montant: montant.au_centime(), textes }
    }

    /// LA SEMAINE DE 35 HEURES D'UN CDDU a ce poste, au `jour`, dans un programme de `genre`. Une fonction que la liste de ce
    /// genre ne nomme pas n'a que les revalorisations de tous les CDDU.
    pub fn la_semaine(&self, fonction: &CleDeGrille, genre: crate::fiche::GenreAudiovisuel, jour: Jour) -> Option<MontantDuJour<'_>> {
        use crate::fiche::GenreAudiovisuel as Genre;
        let ligne = self.lignes.la_ligne(fonction.as_str())?;
        let (liste, du_genre): (_, &[Revalorisation]) = match (genre, &ligne.fiction, &ligne.flux) {
            (Genre::Fiction, Some(liste), _) => (Some(liste), &self.fiction),
            (Genre::Flux, _, Some(liste)) => (Some(liste), &self.flux),
            (Genre::Fiction | Genre::Flux, _, _) => (None, &[]),
            (Genre::Autre, _, _) => (None, &self.autre),
        };
        Some(GrilleRevalorisee::revalorise(ligne.cddu.as_ref()?, liste, jour, self.cddu.iter().chain(du_genre)))
    }

    /// LE MOIS D'UN PERMANENT A CE POSTE, pour 35 heures par semaine, au `jour`.
    pub fn le_mois(&self, fonction: &CleDeGrille, jour: Jour) -> Option<MontantDuJour<'_>> {
        let ligne = self.lignes.la_ligne(fonction.as_str())?;
        Some(GrilleRevalorisee::revalorise(ligne.cdi.as_ref()?, None, jour, self.cdi.iter()))
    }
}

regles! {
    /// LA SEMAINE DES TECHNICIENS DE LA 3097, par fonction, et les heures qu'elle paie.
    pub struct SemaineDuCinema {
        pub lignes: ParLigne<SemaineDUneFonction>,
        pub heures: HeuresEtMajorees,
        /// Le film sous derogation (titre II, annexe III).
        pub annexe_iii: AnnexeIii,
    }
}

regles! {
    /// La semaine d'une fonction, et le montant qu'un avenant lui donne depuis.
    pub struct SemaineDUneFonction {
        pub semaine: MontantDeLaGrille,
        pub ensuite: Option<SemaineReevaluee>,
    }
}

regles! {
    /// Un montant qui en remplace un autre au jour que son texte dit.
    pub struct SemaineReevaluee {
        pub depuis: DepuisLe,
        pub semaine: MontantDeLaGrille,
    }
}

regle! {
    /// LES HEURES D'UNE SEMAINE, dont une part se paie majoree (« 35 heures au salaire horaire de base et 4 heures majorées de
    /// 25 % »).
    pub struct HeuresEtMajorees {
        pub semaine: HeuresParUnite,
        pub au_taux_de_base: HeuresParUnite,
        pub majorees: HeuresParUnite,
        pub majoration: Taux,
    }
}

impl HeuresEtMajorees {
    /// Ce que la semaine paie, compte en heures au taux de base.
    pub fn payees(&self) -> HeuresParUnite {
        self.au_taux_de_base + self.majorees + self.majorees * self.majoration.en_coefficient()
    }
}

regle! {
    /// Le salaire d'un film sous derogation : au-dela du socle, cette part de la difference.
    pub struct AnnexeIii {
        pub au_dela: Borne<MontantUnitaire>,
        pub part: Taux,
    }
}

impl AnnexeIii {
    /// Le salaire garanti pour `semaine`.
    pub fn garanti(&self, semaine: MontantUnitaire) -> MontantUnitaire {
        let socle = self.au_dela.nombre();
        if self.au_dela.retient(semaine) {
            socle + (semaine - socle).fois_taux(self.part)
        } else {
            semaine
        }
    }
}

impl SemaineDuCinema {
    /// LA SEMAINE DE LA FONCTION `fonction`, au `jour`.
    pub fn la_semaine(&self, fonction: &CleDeGrille, jour: Jour) -> Option<&MontantDeLaGrille> {
        let ligne = self.lignes.la_ligne(fonction.as_str())?;
        Some(match &ligne.ensuite {
            Some(e) if e.depuis.jour <= jour => &e.semaine,
            Some(_) | None => &ligne.semaine,
        })
    }
}

regles! {
    /// Les artistes-interpretes de la 3097 (titre III) : un long-metrage, un court-metrage, et les roles de complement d'un
    /// long-metrage.
    pub struct ArtistesDuCinema {
        pub long: EngagementAuCinema,
        pub court: EngagementAuCinema,
        pub complement: ParLigne<EngagementAuCinema>,
    }
}

regle! {
    /// L'engagement d'un artiste au cinema : a la journee, a la semaine de cinq et de six jours.
    pub struct EngagementAuCinema {
        pub journee: MontantDUneCase,
        pub semaine_5j: MontantDUneCase,
        pub semaine_6j: MontantDUneCase,
    }
}

/// LES LIGNES D'UN TABLEAU, dans l'ordre du texte, chacune sa regle, par sa cle (une fonction, un niveau).
#[derive(Debug, Clone, Deserialize)]
#[serde(bound(deserialize = "R: Deserialize<'de>"))]
pub struct ParLigne<R>(#[serde(deserialize_with = "socle::forme::en_ordre")] Vec<(String, R)>);

impl<R: socle::valeur_de_texte::Regle> socle::valeur_de_texte::Regle for ParLigne<R> {}

impl<R> ParLigne<R> {
    pub fn la_ligne(&self, cle: &str) -> Option<&R> {
        self.0.iter().find(|(k, _)| k == cle).map(|(_, r)| r)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &R)> {
        self.0.iter().map(|(k, r)| (k.as_str(), r))
    }
}

regles! {
    /// UNE GRILLE D'UNE CONVENTION : qui elle vise (population, statut, unite de paie, categories du metier, codes,
    /// conditions sur le spectacle, l'entreprise, le salarie et la duree du contrat), ses valeurs par classement, et ce qui
    /// la ramene a l'heure ou l'abat. Sa `source` est l'en-tete de son tableau.
    pub struct Grille {
        pub source: crate::source::Fondement,
        pub valeurs: ValeursDeLaGrille,
        /// Les heures que sa valeur paie : dites, la grille se ramene a l'heure. Une valeur a l'heure en paie une.
        pub heures: Option<HeuresDeLaValeur>,
        pub si_contrat: Option<DureeDuContrat>,
        pub abattement_max: Option<AbattementAuPlus>,
        pub forfait: Option<ForfaitDUneJournee>,
    }
    designe {
        pub nom: Mots,
        /// La population que la grille vise ; absente, toutes.
        #[serde(default, deserialize_with = "crate::natures::population::option::deserialize")]
        pub population: Option<crate::natures::Paie>,
        /// Le statut que la grille vise ; absent, tous.
        pub statut: Option<crate::fiche::Statut>,
        /// Ce que sa valeur paie (le cachet, l'heure, le jour, la semaine, le mois) : l'unite d'une rubrique, la meme notion.
        pub unite: crate::catalogue::Unite,
        /// Les lignes de minima des metiers qu'elle vise (`emplois-base.json`, `minima.<idcc>`).
        pub categories: Option<Vec<CleDeGrille>>,
        pub codes: Option<Vec<crate::emplois::CodeEmploi>>,
        pub si_spectacle: Option<SiSpectacle>,
        pub si_entreprise: Option<SiEntreprise>,
        pub si_salarie: Option<SiSalarie>,
        /// Les grilles qu'elle remplace, par leur `nom`.
        pub remplace: Option<Vec<Mots>>,
    }
}

regles! {
    /// CE QUE DIT CHAQUE LIGNE D'UNE GRILLE : un montant, ou un indice que la valeur du point change en montant.
    pub enum ValeursDeLaGrille {
        Montants(GrilleDeMontants),
        Indices(GrilleAIndices),
    }
}

regles! {
    /// UNE GRILLE QUI ECRIT SES MONTANTS, et ceux qu'elle ecrit sous une condition.
    pub struct GrilleDeMontants {
        pub lignes: ParLigne<MontantDeLaGrille>,
        pub majorations: Option<Vec<MajorationDesMontants>>,
    }
}

regle! {
    /// LE MONTANT D'UNE LIGNE D'UN TABLEAU DE SALAIRES, et cette ligne.
    pub struct MontantDeLaGrille {
        pub montant: MontantDUneCase,
    }
    designe {
        /// Le niveau ou le texte range la fonction, quand ses majorations se lisent par niveau.
        pub niveau: Option<CleDeGrille>,
    }
}

regles! {
    /// CE QU'UNE GRILLE FIXE SOUS UNE CONDITION : le montant que le texte ecrit alors pour la ligne, ou pour le niveau de la
    /// ligne, a la place du premier. De plusieurs qui valent, la derniere.
    pub struct MajorationDesMontants {
        pub quand: QuandMajorer,
        pub montants: ParLigne<MontantDeLaGrille>,
    }
}

regle! {
    /// QUI UNE MAJORATION VISE, dans les mots de son texte (`dit`), que la phrase d'un minimum reprend.
    pub struct QuandMajorer {
        pub dit: MotsDuTexte,
        pub anciennete: Option<Borne<Duree<EnMois>>>,
    }
    designe {
        /// La case de la fiche d'ou l'anciennete se compte.
        pub depuis: Option<ChampDAnciennete>,
        pub si_entreprise: Option<SiEntreprise>,
        pub si_salarie: Option<SiSalarie>,
    }
}

regles! {
    /// UNE GRILLE QUI ECRIT DES INDICES (la 1922) : les premiers points a la valeur du point A, les suivants a celle du
    /// point B (« SC = (120 × valeur du point A) + (Z × valeur du point B) »).
    pub struct GrilleAIndices {
        pub formule: PointsDeValeurA,
        pub valeur: ValeurDuPoint,
        pub lignes: ParLigne<IndiceDeLaFonction>,
        pub majorations: Option<Vec<MajorationEnPoints>>,
    }
}

regle! {
    /// Combien de points valent le point A.
    pub struct PointsDeValeurA {
        pub points: Points,
    }
}

regle! {
    /// Ce que valent le point A et le point B.
    pub struct ValeurDuPoint {
        pub a: MontantUnitaire,
        pub b: MontantUnitaire,
    }
}

regle! {
    /// L'indice de reference d'une ligne.
    pub struct IndiceDeLaFonction {
        pub indice: Points,
    }
}

regles! {
    /// LES POINTS QU'UNE CONDITION AJOUTE a l'indice d'une fonction, selon cet indice. Toutes celles qui valent s'ajoutent.
    pub struct MajorationEnPoints {
        pub quand: QuandMajorer,
        pub points: Vec<PointsSelonLIndice>,
    }
}

regle! {
    /// Les points ajoutes aux fonctions dont l'indice de reference est entre ces bornes.
    pub struct PointsSelonLIndice {
        pub de: Option<Borne<Points>>,
        pub jusqu_a: Option<Borne<Points>>,
        pub points: Points,
    }
}

regles! {
    /// LES HEURES QUE PAIE LA VALEUR D'UNE GRILLE : celles d'un mois, que le texte dit (« pour 151,67 h ») ou qui se comptent
    /// d'une semaine (« base 35 heures ») ; celles de sa semaine ou de sa journee.
    pub enum HeuresDeLaValeur {
        DuMois(HeuresDites),
        DuMoisParSemaine(HeuresDites),
        DeLUnite(HeuresDeLUnite),
    }
}

regle! {
    /// Les heures d'un mois, ou d'une semaine.
    pub struct HeuresDites {
        pub heures: Heures,
    }
}

regle! {
    /// Les heures d'une unite de paie : une journee, une semaine.
    pub struct HeuresDeLUnite {
        pub heures: HeuresParUnite,
    }
}

regle! {
    /// La duree du contrat qu'une grille vise (« un contrat de moins de 5 jours »).
    pub struct DureeDuContrat {
        pub duree: Borne<Duree<EnJours>>,
    }
}

regle! {
    /// L'abattement que la valeur d'une grille peut subir au plus, quand la paie ne dit pas ce dont il depend.
    pub struct AbattementAuPlus {
        pub taux: Taux,
    }
    designe {
        pub motif: Mots,
    }
}

regle! {
    /// UNE JOURNEE PAYEE AU FORFAIT DE MOINS D'HEURES QU'ELLE N'EN COMPTE (la 3252 : un mannequin, de 5 a 8 h, est paye 5 h) :
    /// le taux horaire ramene a toutes ses heures est la part de l'une dans l'autre.
    pub struct ForfaitDUneJournee {
        pub paye: HeuresParUnite,
        pub jusqu_a: HeuresParUnite,
    }
    designe {
        pub motif: Mots,
    }
}

/// L'anciennete qu'une majoration demande : depuis la case `champ` de la fiche du salarie.
#[derive(Debug, Clone, Copy)]
pub struct ConditionDAnciennete {
    pub champ: ChampDAnciennete,
    pub ans: Borne<Duree<EnMois>>,
}

impl ConditionDAnciennete {
    /// Celui qui a rempli la case de `depuis` la remplit-il au `jour` ? « après 3 ans » : trois ans accomplis.
    pub fn remplie(&self, depuis: &Jour, jour: &Jour) -> bool {
        self.ans.reportee(socle::date::Anciennete::from).accomplie(socle::date::Anciennete::revolue(depuis, jour))
    }
}

/// LA CASE D'OU SE COMPTE UNE ANCIENNETE (`anciennete.champ`) : une date de la fiche du salarie, qu'une grille nomme.
/// Une autre se refuse a la lecture de la table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampDAnciennete {
    /// Le poste occupe depuis (`ChampsSalarie::metier`, `poste_depuis`).
    PosteDepuis,
}

impl ChampDAnciennete {
    /// La case de la fiche du salarie.
    pub fn cle(self) -> crate::fiche::CasePieceSalarie {
        match self {
            ChampDAnciennete::PosteDepuis => crate::fiche::CasePieceSalarie::PosteDepuis,
        }
    }

    /// Sa date dans les cases du metier de la fiche ; `None` : la fiche ne la dit pas.
    pub fn dans(self, metier: &crate::fiche::CasesDuMetier) -> Option<Jour> {
        match self {
            ChampDAnciennete::PosteDepuis => metier.poste_depuis,
        }
    }
}

/// La case attendue `attendu` est-elle celle de la fiche ? Aucune attente : oui ; une case vide ne remplit aucune
/// attente.
fn vaut<T: PartialEq>(attendu: &Option<T>, case: &Option<T>) -> bool {
    attendu.as_ref().is_none_or(|a| case.as_ref() == Some(a))
}

/// Ce que la case `case` de la fiche dit de l'attente `attendu` (`SiSalarie::dite`) : aucune attente, ou la case dit ce
/// qu'elle attend, `Some(true)` ; elle dit autre chose, `Some(false)` ; vide, `None`.
fn lue<T: PartialEq>(attendu: &Option<T>, case: &Option<T>) -> Option<bool> {
    match (attendu, case) {
        (None, _) => Some(true),
        (Some(_), None) => None,
        (Some(a), Some(c)) => Some(a == c),
    }
}

/// CE QU'UNE CONDITION DE GRILLE ATTEND DU SPECTACLE DE LA PAIE (`si_spectacle`) : chaque case qu'elle nomme, dans la
/// forme de la fiche (`droit::fiche::ChampsSpectacle`) ; une case qu'elle ne declare pas se refuse a la lecture.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiSpectacle {
    pub genre_audiovisuel: Option<crate::fiche::GenreAudiovisuel>,
    pub derogation_annexe_iii_3097: Option<bool>,
}

impl SiSpectacle {
    /// Le spectacle `sp` remplit-il la condition ? Une paie sans spectacle ne remplit aucune condition sur lui.
    pub fn remplie(&self, sp: Option<&crate::fiche::ChampsSpectacle>) -> bool {
        match sp {
            Some(sp) => vaut(&self.genre_audiovisuel, &sp.genre_audiovisuel) && vaut(&self.derogation_annexe_iii_3097, &sp.derogation_annexe_iii_3097),
            None => self.genre_audiovisuel.is_none() && self.derogation_annexe_iii_3097.is_none(),
        }
    }
}

/// CE QU'UNE CONDITION DE GRILLE ATTEND DE LA FICHE ENTREPRISE (`si_entreprise`), dans sa forme
/// (`droit::fiche::ChampsEntreprise`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiEntreprise {
    pub type_radio_1922: Option<crate::fiche::TypeRadio1922>,
    pub cinquante_salaries_3241: Option<bool>,
}

impl SiEntreprise {
    pub fn remplie(&self, ent: &crate::fiche::ChampsEntreprise) -> bool {
        vaut(&self.type_radio_1922, &ent.type_radio_1922) && vaut(&self.cinquante_salaries_3241, &ent.cinquante_salaries_3241)
    }
}

/// CE QU'UNE CONDITION DE GRILLE, UN ABATTEMENT (`AbattementDUneCategorie::si_salarie`) OU UN MINIMUM
/// (`MinimumDeLAnnexe::si_salarie`) ATTEND DE LA FICHE DU SALARIE (`si_salarie`), dans sa forme : des cases du metier
/// (`ChampsSalarie::metier`), et le forfait en jours, case d'un permanent (`ChampsSalarie::permanent`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiSalarie {
    pub echelon_ccneac: Option<crate::fiche::EchelonCcneac>,
    pub stagiaire_ccneac: Option<crate::fiche::StagiaireCcneac>,
    pub experimente_3241: Option<bool>,
    pub forfait_jours: Option<bool>,
}

impl SiSalarie {
    /// CE QUE LA FICHE DIT DE CE QU'ELLE ATTEND, ses cases du metier `metier` (que la grille trouvee ouvre) et celles
    /// d'un permanent `permanent` (`None` : le contrat n'est pas paye au mois, il n'a pas de case de forfait, et ce qui
    /// attend un forfait ne vaut pas pour lui) : `Some(true)`, chaque case qu'elle nomme dit ce qu'elle attend ;
    /// `Some(false)`, l'une dit autre chose ; `None`, aucune ne dit autre chose et l'une est vide. Un minimum qu'elle
    /// conditionne peut valoir tant que la fiche ne dit pas autre chose (`MinimumDeLAnnexe::peut_valoir`) : une case vide
    /// tire vers le bas.
    pub fn dite(&self, metier: &crate::fiche::CasesDuMetier, permanent: Option<&crate::fiche::CasesDuPermanent>) -> Option<bool> {
        let forfait = match permanent {
            Some(p) => lue(&self.forfait_jours, &p.forfait_jours),
            None => Some(self.forfait_jours.is_none()),
        };
        let lues = [lue(&self.echelon_ccneac, &metier.echelon_ccneac), lue(&self.stagiaire_ccneac, &metier.stagiaire_ccneac), lue(&self.experimente_3241, &metier.experimente_3241), forfait];
        if lues.contains(&Some(false)) {
            return Some(false);
        }
        lues.iter().all(|x| *x == Some(true)).then_some(true)
    }

    /// Les cases du metier `metier` (que la grille trouvee ouvre) et celles d'un permanent `permanent` (`None` : le
    /// contrat n'est pas paye au mois, elles ne disent rien) remplissent-elles la condition ? Chaque case qu'elle nomme
    /// dit ce qu'elle attend (`dite`) : une case vide n'en remplit aucune.
    pub fn remplie(&self, metier: &crate::fiche::CasesDuMetier, permanent: Option<&crate::fiche::CasesDuPermanent>) -> bool {
        self.dite(metier, permanent) == Some(true)
    }

    /// Les cases de la fiche du salarie qu'elle nomme.
    pub fn cases(&self) -> Vec<crate::fiche::CasePieceSalarie> {
        use crate::fiche::CasePieceSalarie;
        [
            self.echelon_ccneac.is_some().then_some(CasePieceSalarie::EchelonCcneac),
            self.stagiaire_ccneac.is_some().then_some(CasePieceSalarie::StagiaireCcneac),
            self.experimente_3241.is_some().then_some(CasePieceSalarie::Experimente3241),
            self.forfait_jours.is_some().then_some(CasePieceSalarie::ForfaitJours),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// LES CONDITIONS D'UNE GRILLE OU D'UNE MAJORATION, telles que l'engagement les confronte a une ligne de paie.
#[derive(Default)]
pub struct Conditions<'a> {
    pub categories: Option<&'a [CleDeGrille]>,
    pub codes: Option<&'a [crate::emplois::CodeEmploi]>,
    pub si_spectacle: Option<&'a SiSpectacle>,
    pub si_entreprise: Option<&'a SiEntreprise>,
    pub si_salarie: Option<&'a SiSalarie>,
    pub anciennete: Option<ConditionDAnciennete>,
    pub duree_du_contrat: Option<Borne<Duree<EnJours>>>,
}

/// LE SALARIE D'UNE PAIE OU D'UNE CARTE, tel qu'un minimum le lit : les conditions d'une grille ou d'une majoration
/// (`Conditions` : sa categorie, son metier, les cases de sa fiche, son anciennete, son contrat, son spectacle, son
/// entreprise) valent-elles pour lui ? C'est par lui qu'une majoration vaut (`Grille::lignes_pour`) et qu'un
/// abattement se retire (`Convention::abattement_pour`). Il refuse quand ce qu'une condition lit lui manque (la date
/// d'ou se compte son anciennete) : le minimum le dit. L'avertissement et l'aide d'une ligne le lisent par le meme
/// chemin (`engagement::minima::SalarieDuMinimum::conditions`). Sans salarie (une carte qui n'en a pas, le detail de
/// l'aide), le minimum entier.
pub type SalarieLu<'a> = &'a dyn Fn(Conditions) -> R<bool>;

/// UNE LIGNE D'UNE GRILLE POUR UN SALARIE : son montant, et les textes qui le disent.
#[derive(Debug, Clone)]
pub struct LigneDeGrille<'g> {
    pub cle: &'g str,
    pub montant: MontantUnitaire,
    pub textes: Vec<&'g crate::source::Fondement>,
}

impl Grille {
    /// SES LIGNES POUR LE SALARIE `salarie`, majorations comprises, et ce qui les majore ; sans salarie (une carte qui n'en a
    /// pas, le detail de l'aide), ses lignes telles qu'elles sont. La seule lecture du montant d'une ligne de grille : la grille
    /// qui vise une ligne de paie (`engagement::minima`, `plancher_grilles`) et le minimum qui en reprend une ligne
    /// (`LigneReprise`, `Convention::montant_pour`).
    pub fn lignes_pour(&self, salarie: Option<SalarieLu>) -> R<(Vec<LigneDeGrille<'_>>, Vec<&MotsDuTexte>)> {
        match &self.valeurs {
            ValeursDeLaGrille::Montants(g) => g.lignes_pour(salarie),
            ValeursDeLaGrille::Indices(g) => g.lignes_pour(salarie),
        }
    }

    /// Les cles de ses lignes : les classements qu'elle connait.
    pub fn classements(&self) -> Vec<&str> {
        match &self.valeurs {
            ValeursDeLaGrille::Montants(g) => g.lignes.iter().map(|(k, _)| k).collect(),
            ValeursDeLaGrille::Indices(g) => g.lignes.iter().map(|(k, _)| k).collect(),
        }
    }

    pub fn conditions(&self) -> Conditions<'_> {
        Conditions {
            categories: self.categories.as_deref(),
            codes: self.codes.as_deref(),
            si_spectacle: self.si_spectacle.as_ref(),
            si_entreprise: self.si_entreprise.as_ref(),
            si_salarie: self.si_salarie.as_ref(),
            anciennete: None,
            duree_du_contrat: self.si_contrat.as_ref().map(|d| d.duree),
        }
    }

    /// Les conditions de chacune de ses majorations.
    pub fn conditions_des_majorations(&self) -> Vec<Conditions<'_>> {
        match &self.valeurs {
            ValeursDeLaGrille::Montants(g) => g.majorations.iter().flatten().map(|m| m.quand.conditions()).collect(),
            ValeursDeLaGrille::Indices(g) => g.majorations.iter().flatten().map(|m| m.quand.conditions()).collect(),
        }
    }

    /// SA VALEUR `montant` RAMENEE A L'HEURE, et les heures qu'elle paie ; rien quand le texte ne dit pas ces heures : elle ne
    /// se compare alors qu'a son unite. Un mois, au centime le plus proche ; une autre unite, au centime vers zero.
    pub fn a_l_heure(&self, montant: MontantUnitaire) -> R<Option<(MontantUnitaire, HeuresPayees)>> {
        let faute = || socle::echec::livree(&BASE, &format!("grilles.{}.heures", self.nom.as_str()));
        let par_unite = |heures: HeuresParUnite| -> R<_> { Ok(Some((montant.par_heure_de_l_unite(heures).ok_or_else(faute)?.au_centime_vers_zero(), HeuresPayees::DeLUnite(heures)))) };
        match (&self.heures, self.unite) {
            (Some(HeuresDeLaValeur::DeLUnite(h)), _) => par_unite(h.heures),
            (Some(dites), _) => {
                let heures = dites.du_mois()?.ok_or_else(faute)?;
                Ok(Some((horaire_du_mensuel(montant, heures).ok_or_else(faute)?, HeuresPayees::DuMois(heures))))
            }
            (None, crate::catalogue::Unite::Heure) => Ok(Some((montant, HeuresPayees::DeLUnite(HeuresParUnite::UNE)))),
            (None, _) => Ok(None),
        }
    }

    /// Se ramene-t-elle a l'heure (`a_l_heure`) ?
    pub fn se_ramene_a_l_heure(&self) -> bool {
        self.heures.is_some() || self.unite == crate::catalogue::Unite::Heure
    }
}

/// Les heures que paie la valeur d'une grille : celles d'un mois, ou celles de son unite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeuresPayees {
    DuMois(Heures),
    DeLUnite(HeuresParUnite),
}

impl HeuresPayees {
    /// « 151,67 », « 35 » : au centieme.
    pub fn dites(self) -> String {
        match self {
            HeuresPayees::DuMois(h) => socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(h)),
            HeuresPayees::DeLUnite(h) => socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(h)),
        }
    }
}

impl HeuresDeLaValeur {
    /// Les heures d'un mois, dites au mois ou comptees de la semaine ; aucune pour celles d'une autre unite.
    pub fn du_mois(&self) -> R<Option<Heures>> {
        Ok(match self {
            HeuresDeLaValeur::DuMois(h) => Some(h.heures),
            HeuresDeLaValeur::DuMoisParSemaine(h) => Some(crate::regles::regles()?.mensualisation.semaines_par_mois.de(h.heures)),
            HeuresDeLaValeur::DeLUnite(_) => None,
        })
    }

    /// Le texte qui les dit.
    pub fn source(&self) -> &crate::source::Fondement {
        match self {
            HeuresDeLaValeur::DuMois(h) | HeuresDeLaValeur::DuMoisParSemaine(h) => &h.source,
            HeuresDeLaValeur::DeLUnite(h) => &h.source,
        }
    }
}

impl ForfaitDUneJournee {
    /// Le taux horaire `horaire` des heures payees, reparti sur toutes celles de la journee : au centime vers zero.
    pub fn sur_toutes_ses_heures(&self, horaire: MontantUnitaire) -> R<MontantUnitaire> {
        let journee = horaire.d_une_unite_de(self.paye).par_heure_de_l_unite(self.jusqu_a).ok_or_else(|| socle::echec::livree(&BASE, "forfait.jusqu_a"))?;
        Ok(journee.au_centime_vers_zero())
    }
}

impl QuandMajorer {
    pub fn conditions(&self) -> Conditions<'_> {
        Conditions {
            si_entreprise: self.si_entreprise.as_ref(),
            si_salarie: self.si_salarie.as_ref(),
            anciennete: match (self.depuis, self.anciennete) {
                (Some(champ), Some(ans)) => Some(ConditionDAnciennete { champ, ans }),
                _ => None,
            },
            ..Conditions::default()
        }
    }
}

impl GrilleDeMontants {
    fn lignes_pour(&self, salarie: Option<SalarieLu>) -> R<(Vec<LigneDeGrille<'_>>, Vec<&MotsDuTexte>)> {
        let mut retenue = None;
        if let Some(salarie) = salarie {
            for m in self.majorations.iter().flatten() {
                if salarie(m.quand.conditions())? {
                    retenue = Some(m);
                }
            }
        }
        let lignes = self
            .lignes
            .iter()
            .map(|(cle, base)| {
                let par_niveau = match &base.niveau {
                    Some(n) => n.as_str(),
                    None => cle,
                };
                let majoree = retenue.and_then(|m| m.montants.la_ligne(par_niveau).map(|x| (m, x)));
                match majoree {
                    Some((m, x)) => LigneDeGrille { cle, montant: x.montant.montant(), textes: vec![&base.source, &x.source, &m.quand.source] },
                    None => LigneDeGrille { cle, montant: base.montant.montant(), textes: vec![&base.source] },
                }
            })
            .collect();
        Ok((lignes, retenue.map(|m| &m.quand.dit).into_iter().collect()))
    }
}

impl GrilleAIndices {
    /// Le salaire d'un mois que paie l'indice `indice` : ses premiers points au point A, les suivants au point B.
    fn salaire(&self, indice: Points) -> MontantUnitaire {
        let a = if indice > self.formule.points { self.formule.points } else { indice };
        a * self.valeur.a + (indice - a) * self.valeur.b
    }

    fn lignes_pour(&self, salarie: Option<SalarieLu>) -> R<(Vec<LigneDeGrille<'_>>, Vec<&MotsDuTexte>)> {
        let mut retenues: Vec<&MajorationEnPoints> = Vec::new();
        if let Some(salarie) = salarie {
            for m in self.majorations.iter().flatten() {
                if salarie(m.quand.conditions())? {
                    retenues.push(m);
                }
            }
        }
        let lignes = self
            .lignes
            .iter()
            .map(|(cle, f)| {
                let mut indice = f.indice;
                let mut textes = vec![&f.source, &self.valeur.source, &self.formule.source];
                for m in &retenues {
                    for p in m.points.iter().filter(|p| p.retient(f.indice)) {
                        indice += p.points;
                        textes.push(&p.source);
                    }
                }
                LigneDeGrille { cle, montant: self.salaire(indice), textes }
            })
            .collect();
        Ok((lignes, retenues.into_iter().map(|m| &m.quand.dit).collect()))
    }
}

impl PointsSelonLIndice {
    /// L'indice de reference `indice` est-il entre ses bornes ?
    fn retient(&self, indice: Points) -> bool {
        self.de.is_none_or(|b| b.retient(indice)) && self.jusqu_a.is_none_or(|b| b.retient(indice))
    }
}

const ILLISIBLE: &str = socle::du_logiciel!("Les minima conventionnels livrés avec le logiciel ne se lisent pas.");

/// LA SEULE LECTURE DE `minima-conventionnels.json`, rangé dans le programme : sa forme, une fois par processus.
pub fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/minima-conventionnels.json"), ILLISIBLE, |mut t: Table| {
        for c in t.conventions.values_mut() {
            let des_grilles = c.grilles.clone();
            for a in c.accords.iter_mut().flatten() {
                for nom in a.grilles_gardees.iter().flatten() {
                    let gardee = des_grilles.iter().flatten().find(|g| g.nom == *nom).ok_or_else(|| socle::echec::livree(&BASE, &format!("grilles_gardees.{}", nom.as_str())))?;
                    a.grilles.get_or_insert_default().push(gardee.clone());
                }
            }
        }
        Ok(t)
    })
}

/// LA TABLE LIVREE SE TIENT. Rangee dans le programme, elle ne change plus apres la compilation : elle se controle dans
/// la suite, avant qu'un binaire ne parte.
#[cfg(test)]
#[test]
fn la_table_livree_se_tient() {
    let tenue = |t: &Table| -> R<()> {
        for (idcc, c) in &t.conventions {
            // Chaque montant qu'un minimum releve, ou une grille par niveau, reprend est dans la table (un minimum sans
            // montant n'en reprend aucun).
            let par_niveau = c.clauses_communes.iter().filter_map(|x| x.techniciens.as_ref()).chain(c.annexes.iter().flat_map(|a| a.values()).filter_map(|a| a.techniciens.as_ref()));
            let par_classement = c.annexes.iter().flat_map(|a| a.values()).filter_map(|a| a.par_classement.as_ref()).flat_map(|p| p.values());
            let niveaux = par_niveau.flat_map(|g| g.niveaux()).chain(par_classement).flat_map(|n| &n.rubriques);
            // Il l'est aussi dans chacun de ses accords, ou il se date (`grille_au`), sauf une ligne de grille reprise, qui
            // n'est que dans les grilles qui la portent (ci-dessous) : une convention qui a des accords ne
            // releve que des montants repris, et ne cite pas de texte de salaires fixe (`RubriqueDeLAnnexe::texte`) ; une
            // convention sans accords cite le sien, a chaque rubrique.
            let grilles: Vec<&Convention> = std::iter::once(c).chain(c.accords.iter().flatten()).collect();
            let datee = c.accords.is_some();
            let mut regles: Vec<&RegleDeLAnnexe> = c.deplacement.iter().flat_map(|d| [&d.quand, &d.paiement]).collect();
            for r in c.metiers.iter().flatten().flat_map(|m| &m.annexes).flat_map(|a| &a.rubriques).chain(niveaux) {
                // Un montant que la convention fixe elle-meme, et qu'aucun accord ne change, garde son texte.
                let mut fixe = !r.minima.is_empty();
                for m in r.minima.iter().filter(|_| datee && r.texte.is_some()) {
                    let montants = grilles.iter().map(|g| g.montant_du(m, None)).collect::<R<Vec<_>>>()?;
                    fixe &= montants.iter().all(|x| x.is_some() && *x == montants[0]);
                }
                if datee && r.texte.is_some() && !fixe {
                    return Err(socle::echec::livree_dite(&BASE, "texte", format!("conventions.{}, {} : une convention qui a des accords de salaires cite le texte de la grille qui lie la compagnie, pas un texte fixe", idcc, r.nom)));
                }
                regles.extend(&r.regles);
                if !datee && r.texte.is_none() {
                    return Err(socle::echec::livree_dite(&BASE, "texte", format!("conventions.{}, {} : une convention sans accords de salaires cite, à chaque rubrique, le texte de salaires qui fixe ses minimums", idcc, r.nom)));
                }
                for m in &r.minima {
                    if datee && r.texte.is_none() && matches!(m.montant, Some(MontantDuMinimum::Ecrit(_))) {
                        return Err(socle::echec::livree_dite(&BASE, "montant", format!("conventions.{}, {}, {} : une convention qui a des accords de salaires reprend chaque montant de sa partie (`annexes`), qui se date", idcc, r.nom, m.quoi)));
                    }
                    // Un tarif repris vit au bareme, qui le date : la table n'en a rien a lire (le test des sources le
                    // retrouve dans chaque bareme livre).
                    // Une ligne de grille reprise vaut aux jours de la grille qui la porte (`peut_valoir`) : au moins
                    // une la porte (la base ou un accord), et chacune qui la porte en lit le montant.
                    match &m.montant {
                        Some(MontantDuMinimum::DUneLigne(l)) => {
                            let portent: Vec<&&Convention> = grilles.iter().filter(|g| g.grille_de_la_ligne(l).is_some()).collect();
                            if portent.is_empty() {
                                return Err(socle::echec::livree(&BASE, &format!("grilles.{}, la ligne {}", l.grille, l.ligne)));
                            }
                            for g in portent {
                                g.montant_du(m, None)?;
                            }
                        }
                        _ if m.tarif_repris().is_none() => {
                            for g in &grilles {
                                g.montant_du(m, None)?;
                            }
                        }
                        _ => {}
                    }
                    // Le minimum d'une journee en plusieurs cachets s'ecrit sous la rubrique de l'un d'eux.
                    if m.journee.as_ref().is_some_and(|j| !j.rubriques().contains(&r.rubrique)) {
                        return Err(socle::echec::livree_dite(&BASE, "journee", format!("conventions.{}, {}, {} : la journée en plusieurs cachets s'écrit sous la rubrique de l'un d'eux", idcc, r.nom, m.quoi)));
                    }
                }
            }
            // Une regle ne dit que des montants que chaque grille imprime.
            let des_annexes = c.annexes.iter().flat_map(|a| a.values());
            let des_genres = des_annexes.clone().flat_map(|a| a.genres.iter().flatten()).map(|g| &g.a_tout_un_personnel);
            let d_un_personnel = c.a_tout_un_personnel.iter().chain(des_annexes.clone().filter_map(|a| a.a_tout_un_personnel.as_ref())).chain(des_genres);
            regles.extend(d_un_personnel.flatten().flat_map(|r| &r.regles));
            let phrases = regles.iter().map(|g| &g.dit).chain(des_annexes.flat_map(|a| a.a_des_genres.iter().flatten()).flat_map(|r| &r.regles).map(|g| &g.dit));
            for phrase in phrases {
                for g in &grilles {
                    phrase.montants(g)?;
                }
            }
            // Chaque partie qu'un releve nomme est une partie de la convention (`annexes`), qui la dit (`partie_dite`).
            for a in c.metiers.iter().flatten().flat_map(|m| &m.annexes) {
                if !c.annexes.as_ref().is_some_and(|x| x.contains_key(&a.annexe)) {
                    return Err(socle::echec::livree_dite(&BASE, "annexe", format!("conventions.{}, {} : la partie {} n'est pas dans `annexes`", idcc, a.nom, a.annexe)));
                }
            }
            // Les metiers qu'un texte designe (un genre, ce qu'un texte ecarte : `MetiersDuTexte`) sont des metiers du
            // catalogue : un code qu'il n'a pas ne designerait personne.
            let catalogue = crate::emplois::base()?;
            for d in c.designes() {
                if let Some(code) = d.metiers.iter().find(|code| !catalogue.emplois.iter().any(|(c, _)| c == *code)) {
                    return Err(socle::echec::livree_dite(&BASE, "metiers", format!("conventions.{}, {:?} : {} n'est pas un métier du catalogue (emplois-base.json) ; `metiers` ne nomme que des codes du catalogue", idcc, d.nom, code)));
                }
            }
            // Chaque genre d'une annexe a sa cle ; une regle de plusieurs genres cite chacun des siens une fois, deux au
            // moins (d'un seul genre, sa place est ce genre), chacun un genre de son annexe.
            for (a, annexe) in c.annexes.iter().flatten() {
                let genres: Vec<&CleDeGenre> = annexe.genres.iter().flatten().map(|g| &g.cle).collect();
                let faute = |dit: String| socle::echec::livree_dite(&BASE, "genres", format!("conventions.{}, annexe {} : {}", idcc, a, dit));
                if let Some((i, g)) = genres.iter().enumerate().find(|(i, g)| genres[..*i].contains(g)) {
                    return Err(faute(format!("deux genres ont la clé {:?} (le {}e) ; chaque genre a la sienne", g.0, i + 1)));
                }
                for g in annexe.a_des_genres.iter().flatten().flat_map(|r| &r.regles) {
                    let cites: Vec<&CleDeGenre> = g.citations.iter().map(|x| &x.genre).collect();
                    if let Some(x) = cites.iter().find(|x| !genres.contains(x)) {
                        return Err(faute(format!("{:?} cite le genre {:?}, que l'annexe n'a pas", g.dit, x.0)));
                    }
                    if cites.len() < 2 || cites.iter().enumerate().any(|(i, x)| cites[..i].contains(x)) {
                        return Err(faute(format!("{:?} cite chacun de ses genres une fois, deux au moins ; la règle d'un seul genre s'écrit dans ce genre", g.dit)));
                    }
                }
            }
            // Une annexe ne fixe a un metier qu'une seule chose : deux releves qui le nomment dans la meme annexe se
            // contrediraient (`Convention::releve_du_metier`).
            let mut nommes = std::collections::BTreeSet::new();
            for m in c.metiers.iter().flatten() {
                for code in &m.metiers {
                    for a in &m.annexes {
                        if !nommes.insert((code.clone(), a.annexe.clone())) {
                            return Err(socle::echec::livree_dite(&BASE, "metiers", format!("conventions.{}, le métier {} est relevé deux fois dans l'annexe {}", idcc, code, a.annexe)));
                        }
                    }
                }
            }
        }
        Ok(())
    };
    if let Err(e) = table().and_then(|t| tenue(&t)) {
        panic!("{}", e);
    }
}

/// Ce que l'IDCC d'un contrat lit du spectacle : s'il est une emission de television de la 1734 (`emission_tv_1734`),
/// et sa clé (le message de refus le nomme par elle).
pub struct SpectacleDuContrat<'a> {
    pub emission_tv_1734: bool,
    pub cle: &'a crate::contexte::IdSpectacle,
}

/// L'IDCC d'un contrat : celui de la compagnie (`idcc`), sauf l'artiste-interprète d'une émission de télévision
/// (`emission_tv_1734` du spectacle) d'une compagnie de la 2642 ou de la 3241, qui relève de la 1734
/// (`minima-conventionnels.json`, la note de la 1734). Le contrat le déclare (S21.G00.40.017), le bulletin l'imprime, le
/// minimum lit sa grille. Artiste-interprète se lit au métier de la paie (`metier` : `emplois::metier_paye`), dans sa
/// famille du catalogue (« Artistes », « Cirque et rue ») : un métier hors catalogue ne dit pas s'il l'est, l'IDCC se
/// refuse (règle 1).
pub fn idcc_du_contrat(idcc: &crate::fiche::Idcc, sp: &SpectacleDuContrat, sal: &crate::fiche::ChampsSalarie, metier: Option<&crate::emplois::Metier>) -> R<crate::fiche::Idcc> {
    let idcc = idcc.clone();
    if (idcc != crate::fiche::IDCC_2642 && idcc != crate::fiche::IDCC_3241) || !sp.emission_tv_1734 || sal.statut.dite().is_some_and(|s| *s != crate::fiche::Statut::Artiste) {
        return Ok(idcc);
    }
    match metier.and_then(|m| m.famille()) {
        None => Err(socle::refus!(
            "Spectacle {}, émission de télévision (convention 1734) : le métier {} de {} n'est pas au catalogue, et \
             le logiciel ne sait pas s'il est artiste-interprète (1734) ou musicien, metteur en scène, artiste de \
             complément (convention de l'entreprise). Choisir un métier du catalogue.",
            sp.cle,
            match (metier, sal.code_emploi_ft.dite()) {
                (Some(m), _) => m.code.to_string(),
                (None, Some(c)) => c.as_ref().to_string(),
                (None, None) => "(aucun)".to_string(),
            },
            match sal.nom.remplie() {
                Some(nom) => nom,
                None => "ce salarié",
            }
        )),
        Some(crate::emplois::FamilleDeMetier::Artistes | crate::emplois::FamilleDeMetier::CirqueEtRue) => Ok(crate::fiche::IDCC_1734),
        Some(_) => Ok(idcc),
    }
}

/// Le plus bas des candidats selon `valeur` (le premier a egalite) : un minimum prend, quand la paie ne dit pas tout,
/// l'hypothese la plus basse.
pub fn plus_bas<T, K: Ord>(v: Vec<T>, valeur: impl Fn(&T) -> K) -> Option<T> {
    let mut mini: Option<(K, T)> = None;
    for x in v {
        let k = valeur(&x);
        if mini.as_ref().is_none_or(|(m, _)| k < *m) {
            mini = Some((k, x));
        }
    }
    mini.map(|(_, x)| x)
}

/// Un minimum : le prix d'une unite (l'heure, le cachet, le service, la journee, la semaine, le mois), d'ou il vient,
/// s'il se compare a l'unite, et les textes qui le disent.
pub struct Plancher {
    pub montant: MontantUnitaire,
    pub quoi: String,
    pub unite: bool,
    pub sources: Vec<crate::source::Source>,
}

/// Un plancher qui se compare a la ligne entiere, et les textes `textes` qui le disent ; aucun : celui de sa grille.
pub fn plancher(montant: MontantUnitaire, quoi: String, textes: &[&crate::source::Fondement]) -> Option<Plancher> {
    Some(Plancher { montant, quoi, unite: false, sources: textes.iter().flat_map(|f| f.sources()).cloned().collect() })
}

impl Table {
    /// La convention `idcc`, si la table la connait.
    pub fn convention(&self, idcc: &crate::fiche::Idcc) -> Option<&Convention> {
        self.conventions.get(idcc)
    }

    /// LES ANNEXES QUE LA CASE « ANNEXE DE LA CONVENTION » DE LA FICHE ENTREPRISE ADMET pour la convention `idcc` : celles
    /// que sa table porte (`Convention::annexes`, les six de la 3090, les six de la 3252) ; aucune pour une convention
    /// sans annexes par activite, ou qu'elle ne connait pas, ou sans convention dite. La fiche n'offre qu'elles
    /// (`routes::fiches::rendue`), et l'enregistrement refuse les autres (`routes::fiches::ecriture`).
    pub fn annexes_de(&self, idcc: Option<&crate::fiche::Idcc>) -> Vec<crate::fiche::AnnexeConvention> {
        idcc.and_then(|i| self.convention(i)).and_then(|c| c.annexes.as_ref()).into_iter().flat_map(|a| a.keys()).filter_map(|p| p.annexe()).collect()
    }
}

/// L'accord de salaires `id` d'une convention de la table (`<idcc>.accords`), ou `None`.
pub fn accord<'a>(t: &'a Table, id: &AccordDeSalaires) -> Option<&'a Convention> {
    t.conventions.values().flat_map(|c| c.accords.iter().flatten()).find(|a| a.id.as_ref() == Some(id))
}

crate::cle_opaque! {
    /// UNE CLE DES GRILLES DES MINIMA : ce qui nomme une ligne ou une colonne des grilles de `minima-conventionnels.json`
    /// (une grille de cachets `music_hall`, une fonction de la 2642 ou de la 3097, un groupe de la 1285, un niveau de
    /// la 3090 `cadre_groupe_1`, une jauge, une periode, une categorie d'une grille), et ce qui la designe ailleurs : la
    /// ligne de minima d'un metier et sa classification 3090 (`emplois-base.json`), la grille et le niveau que la prime
    /// d'anciennete lit (`clauses-conventionnelles-base.json`). `decisions-t8.md` Q4 (b) : un type opaque, sans liste
    /// dans le code ; celles que le moteur lit sont des constantes.
    ///
    /// Clé de grille des minima : ce qui nomme une ligne ou une colonne des grilles de `minima-conventionnels.json`
    /// (une grille de cachets `music_hall`, une fonction de la 2642 ou de la 3097, un groupe de la 1285, un niveau de
    /// la 3090, une jauge, une période, une catégorie de grille, le groupe d'une majoration) et ce qui la désigne : la
    /// ligne de minima d'un métier et sa classification 3090 (`emplois-base.json`), les niveaux et les grilles de la
    /// prime d'ancienneté (`clauses-conventionnelles-base.json`). Une clé du logiciel, non vide ; celles que le moteur
    /// lit sont des constantes (`TECHNIQUE`, `ADMINISTRATIF`, `ACTEUR`, `CIRQUE`). Le nom d'une grille (`nom`, que
    /// `remplace` cite) et les classements de ses `valeurs` restent leur texte. Un test de structure tient que chaque
    /// clé citée existe là où elle désigne (`chaque_cle_citee_existe_dans_le_fichier_qu_elle_designe`).
    pub struct CleDeGrille, "clé de grille des minima";
}

impl socle::valeur_de_texte::Designation for CleDeGrille {}

impl socle::valeur_de_texte::Designation for ChampDAnciennete {}

impl socle::valeur_de_texte::Designation for SiSpectacle {}

impl socle::valeur_de_texte::Designation for SiEntreprise {}

impl socle::valeur_de_texte::Designation for SiSalarie {}

/// La grille technique de la classification 3090 (`classification_3090.grille`).
pub const TECHNIQUE: CleDeGrille = CleDeGrille::du_moteur("technique");
/// La grille administrative de la classification 3090.
pub const ADMINISTRATIF: CleDeGrille = CleDeGrille::du_moteur("administratif");
/// La ligne de minima de l'artiste-interprete de la 3097 (titre III).
pub const ACTEUR: CleDeGrille = CleDeGrille::du_moteur("acteur");

crate::cle_opaque! {
    /// UNE PARTIE D'UNE CONVENTION : ce par quoi un releve range ce qu'elle fixe a un metier (`MetierDansLAnnexe::annexe`),
    /// et la cle de ses grilles (`Convention::annexes`, ou `Annexe` dit son nom et son passage) : une annexe de la 3090,
    /// « 1 » a « 6 », le code de la case de la fiche Employeur (`fiche::AnnexeConvention`, `de_l_annexe`) ; un titre par
    /// personnel de la 1285 (« artistes_dramatiques »), qu'aucune case ne dit.
    ///
    /// Partie d'une convention, par laquelle un relevé range ce qu'elle fixe à un métier et la clé de ses grilles :
    /// `Convention::annexes`, son nom et son passage dans `Annexe`) : une annexe de la 3090 (le code de la case de la
    /// fiche Employeur, `de_l_annexe`), un titre par personnel de la 1285, la grille d'un article de ses accords de
    /// salaires qui vaut pour plusieurs titres (l'art. 1.1.1, pour les artistes dramatiques et chorégraphiques), ou une
    /// grille de cet article pour une partie d'un personnel (un des quatre ensembles des musiciens de X.3.3, les chœurs
    /// ou les solistes de X.3.4), qu'aucune case ne dit ; un de ses relevés nomme-t-il un métier dans une partie
    /// (`Convention::nomme_dans` : l'artiste de cirque, `ARTISTES_DE_CIRQUE`, dont la date de paiement suit X.3.5.4) ;
    /// celle de la compagnie, quand la fiche la dit et que la convention l'a (`Convention::partie_de_l_entreprise`), et
    /// telle qu'une phrase la nomme (`Convention::partie_dite`.
    pub struct PartieDeLaConvention, "partie d'une convention";
}

impl PartieDeLaConvention {
    /// La partie qu'est l'annexe `a` de la fiche Employeur.
    pub fn de_l_annexe(a: crate::fiche::AnnexeConvention) -> PartieDeLaConvention {
        PartieDeLaConvention::du_moteur(a.as_str())
    }

    /// L'annexe de la fiche Employeur qu'elle est, quand elle en est une.
    pub fn annexe(&self) -> Option<crate::fiche::AnnexeConvention> {
        crate::fiche::AnnexeConvention::du_code(self.as_str())
    }
}

/// Les clauses communes de la 3090, dont un minimum ou une regle reprend un montant comme d'une annexe
/// (`ClausesCommunes::montants`).
pub const CLAUSES_COMMUNES: PartieDeLaConvention = PartieDeLaConvention::du_moteur("clauses_communes");

/// La partie des artistes de cirque de la 1285 (X.3.5, titre XVII), ou leur releve les nomme : la date de paiement de
/// leurs salaires (X.3.5.4, `droit::versement::au_plus_tard_cirque_1285`) ne vaut que pour eux.
pub const ARTISTES_DE_CIRQUE: PartieDeLaConvention = PartieDeLaConvention::du_moteur("artistes_de_cirque");

crate::cle_opaque! {
    /// L'IDENTIFIANT D'UN ACCORD DE SALAIRES (`kali-1285-accord-salaires-20260701`) : l'`id` d'un accord de
    /// `minima-conventionnels.json`, que nomme une valeur du bareme datee par lui (`accord`) ; il relie le bareme aux
    /// minima.
    pub struct AccordDeSalaires, "accord de salaires";
}

/// La compagnie adherente de `organisation` l'est-elle d'une organisation d'employeurs signataire de l'accord ?
/// `organisation` est la cle que le bareme reconnait (`forme_bareme::Pile::organisation`, la seule porte :
/// `Contexte::organisation_reconnue`, `contexte::EpoquesDuBareme`) ; les signataires s'ecrivent par ces cles.
pub fn signataire(accord: &Convention, organisation: Option<&OrganisationPatronale>) -> bool {
    organisation.is_some_and(|o| accord.signataires.iter().flatten().any(|x| x == o))
}

/// LE JOUR OU UNE STIPULATION D'UN ACCORD, DATEE `depuis` PAR L'ACCORD, LIE LA COMPAGNIE ADHERENTE DE `organisation` :
/// `depuis` pour l'adherente d'une organisation signataire (C. trav. L2262-1 : l'accord oblige « les signataires ou
/// membres des organisations ou groupements signataires »), le jour de l'extension pour toute autre compagnie de la
/// convention (`etendu_le` ; L2261-15), au plus tot `depuis` ; `None` tant que l'accord n'est pas etendu et ne la lie
/// pas. Les deux articles : `atelier/reference/sources/legi-entrepot/articles.jsonl.gz`. Les minima d'un accord
/// (`grille_au`) et les valeurs datees du bareme qui en viennent (`forme_bareme::Datee::accord`) se lisent ici.
pub fn lie_depuis(accord: &Convention, organisation: Option<&OrganisationPatronale>, depuis: Jour) -> Option<Jour> {
    if signataire(accord, organisation) {
        return Some(depuis);
    }
    Some(accord.etendu_le?.max(depuis))
}

/// LA GRILLE DE LA CONVENTION `idcc` QUI LIE LA COMPAGNIE AU `jour` : celle du dernier de ses accords (`accords`) dont
/// les minima (`en_vigueur`) la lient a ce jour (`lie_depuis`), avec le jour depuis lequel il la lie ; a defaut, la
/// grille de la convention elle-meme. `None` : la table ne connait pas la convention. Avec elle, la cle des cases du
/// metier (`ParLaGrille`) : seule une grille trouvee les ouvre.
pub fn grille_au<'a>(t: &'a Table, idcc: &crate::fiche::Idcc, organisation: Option<&OrganisationPatronale>, jour: Option<Jour>) -> Option<(&'a Convention, Option<Jour>, ParLaGrille)> {
    let base = t.convention(idcc)?;
    let lie = |a: &'a Convention| {
        // Un accord qui ne dit pas quand ses minima entrent en vigueur ne lie personne.
        let depuis = lie_depuis(a, organisation, a.en_vigueur?)?;
        jour.filter(|j| *j >= depuis).map(|_| (a, Some(depuis)))
    };
    let (grille, depuis) = match base.accords.iter().flatten().rev().find_map(lie) {
        Some(retenu) => retenu,
        None => (base, None),
    };
    Some((grille, depuis, ParLaGrille(())))
}

/// LA CLE DES CASES DU METIER (`fiche::Piece::Metier`) : l'echelon, le poste, l'artiste stagiaire, l'experience que
/// seule une grille des minima lit, et la jauge de la salle que seule la prime d'anciennete d'un technicien de l'annexe I
/// lit. Seule une grille trouvee pour la convention a un jour la donne (`grille_au`) ; la prime d'anciennete tient la
/// sienne (`clauses::prime_anciennete`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParLaGrille(());

impl ParLaGrille {
    /// La cle de la grille de l'annexe I qui donne la prime d'anciennete d'un technicien (`clauses::prime_anciennete`).
    pub(crate) fn de_l_annexe() -> ParLaGrille {
        ParLaGrille(())
    }
}

/// Ce qu'un minimum compare : le prix d'une heure, d'un cachet, d'un service, ou d'une unite de grille ou de rubrique
/// (la journee, la semaine, le mois, un repas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Par {
    Heure,
    Cachet,
    Service,
    Unite,
}

/// Le minimum conventionnel d'une ligne de paie, tel que les avertissements le lisent : le montant, la grille d'ou il
/// vient, ce qu'il compare, et les passages qui le fixent (`sources` : ceux du minimum releve, ou du tarif de l'avenant
/// de salaires ; vide quand rien ne les situe), ou « Voir la convention » l'ouvre (`source::TexteALire::la_convention`).
#[derive(Debug, Clone, PartialEq)]
pub struct Minimum {
    /// Le prix d'une unite de ce qu'il compare (`par`).
    pub montant: MontantUnitaire,
    pub quoi: String,
    pub par: Par,
    pub sources: Vec<crate::source::Source>,
}
