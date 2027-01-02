//! Les minima conventionnels : la table livree (`minima-conventionnels.json`, une grille par convention), lue par sa
//! forme (`Table`, la seule lecture : `table`), ses paliers, les accords de salaires qui la suivent et depuis quand ils
//! lient une compagnie, et ce qu'un minimum est. Les confronter a une paie, et l'avertir, est l'affaire de l'engagement
//! (`engagement::minima`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use crate::fiche::Lue;
use socle::conditions::{ChomeDeDroit, CinquanteSalaries3241, DerogationAnnexeIii3097, EmissionTv1734, Experimente3241, ForfaitJours};
use socle::date::{Duree, EnJours, EnMois, Jour};
use socle::fichiers::CheminRelatif;

/// Les minima conventionnels livres, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("minima-conventionnels.json");
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, Jours, Montant, MontantUnitaire, NombreDeMois, NonNul, Par, ParUnite, Points, Semaines, Services, Taux};

use crate::forme_bareme::OrganisationPatronale;

use crate::source::{regle, regles};
use socle::valeur_de_texte::{Borne, Libelle, MontantDUneCase, Mots, MotsDuTexte, Palier, PrixDe, Unique, ValeurDeTexte};

// ------------------------------------------------------------ la forme du fichier

regles! {
    pub struct Table {
        pub conventions: BTreeMap<crate::fiche::Idcc, Convention>,
        pub accords: BTreeMap<crate::fiche::Idcc, Vec<Convention>>,
    }
}

regles! {
    pub struct Convention {
        pub fixee_par: TexteDeSalaires,
        pub heures_du_mois: Option<HeuresDeLaValeur>,
        pub annexes: Option<BTreeMap<PartieDeLaConvention, Annexe>>,
        pub clauses_communes: Option<ClausesCommunes>,
        pub grilles: Option<Vec<Grille>>,
        pub grilles_complementaires: Option<Vec<Grille>>,
        pub fonctions_revalorisees: Option<GrilleRevalorisee>,
        pub techniciens_du_cinema: Option<SemaineDuCinema>,
        pub artistes_du_cinema: Option<ArtistesDuCinema>,
        pub permanents_du_cinema: Option<TableauDeSalaires<NombreDeMois, ParLigne<MontantDeLaGrille>>>,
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
    designe {
        pub id: Option<AccordDeSalaires>,
        pub signataires: Option<Vec<OrganisationPatronale>>,
        pub grilles_gardees: Option<Vec<Mots>>,
    }
}

regle! {
    pub struct TexteDeSalaires {
        pub nom: MotsDuTexte,
        pub en_vigueur: Jour,
        pub etendu_le: Option<Jour>,
    }
}

regles! {
    pub struct EnDeplacement {
        pub quand: RegleDeLAnnexe,
        pub paiement: RegleDeLAnnexe,
        pub frais: Vec<FraisSansTarif>,
    }
}

regles! {
    pub struct FraisSansTarif {
        pub source: crate::source::Fondement,
    }
    designe {
        pub frais: Mots,
        pub paye: Mots,
    }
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

impl socle::valeur_de_texte::Designation for APersonnel {}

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

regles! {
    pub struct RubriqueDUnPersonnel {
        pub sauf: Option<MetiersDuTexte>,
        pub regles: Vec<RegleDeLAnnexe>,
        pub pourcentage: Option<PourcentageReleve>,
        #[serde(skip)]
        pub genres: Vec<MetiersDuTexte>,
    }
    designe {
        pub pour: APersonnel,
        pub rubrique: crate::catalogue::RegleDeRubrique,
        pub nom: Libelle,
    }
}

regles! {
    pub struct GenreDeLAnnexe {
        pub genre: MetiersDuTexte,
        pub a_tout_un_personnel: Vec<RubriqueDUnPersonnel>,
    }
    designe {
        pub cle: CleDeGenre,
    }
}

/// LA CLE D'UN GENRE DE SPECTACLE d'une annexe (`GenreDeLAnnexe::cle`) : ce par quoi chaque citation d'une regle de
/// plusieurs genres dit le sien (`CitationDUnGenre`). Une par genre de l'annexe (`table`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct CleDeGenre(String);

impl socle::valeur_de_texte::Designation for CleDeGenre {}

regles! {
    pub struct RubriqueDeGenres {
        pub sauf: Option<MetiersDuTexte>,
        pub regles: Vec<RegleDeGenres>,
    }
    designe {
        pub pour: APersonnel,
        pub rubrique: crate::catalogue::RegleDeRubrique,
        pub nom: Libelle,
    }
}

regles! {
    pub struct RegleDeGenres {
        pub citations: Vec<CitationDUnGenre>,
    }
    designe {
        pub dit: PhraseDeRegle,
        #[serde(default)]
        pub chome_de_droit: ChomeDeDroit,
    }
}

regles! {
    pub struct CitationDUnGenre {
        pub source: crate::source::Fondement,
    }
    designe {
        pub genre: CleDeGenre,
    }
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
            regles.push(RegleDeLAnnexe { dit: g.dit.clone(), source: Some(crate::source::Fondement::de(sources)), chome_de_droit: g.chome_de_droit });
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
            _quoi: socle::forme::NonLue::default(),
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
    nom: Libelle,
    metiers: Vec<crate::emplois::CodeEmploi>,
    pub source: crate::source::Fondement,
}

/// La forme ecrite de `MetiersDuTexte`, avant que sa liste se verifie.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MetiersDuTexteEcrit {
    nom: Libelle,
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

impl socle::valeur_de_texte::Regle for MetiersDuTexte {}

impl MetiersDuTexte {
    /// Le metier `code` en est-il ?
    pub fn compte(&self, code: &crate::emplois::CodeEmploi) -> bool {
        self.metiers.contains(code)
    }
}

regle! {
    pub struct PourcentageReleve {
        pub taux: Taux,
    }
}

impl RubriqueDUnPersonnel {
    /// Elle, comme une rubrique que l'annexe prevoit pour un metier (`RubriqueDeLAnnexe`) : sans minimum, ni regle du
    /// metier ; elle est ce que l'annexe fixe a tout un personnel (`du_personnel`).
    fn dans_l_annexe(&self) -> RubriqueDeLAnnexe {
        RubriqueDeLAnnexe {
            rubrique: self.rubrique.clone(),
            nom: self.nom.clone(),
            minima: Vec::new(),
            regles: Vec::new(),
            pourcentage: None,
            du_personnel: vec![self.clone()],
            par_le_personnel_seul: true,
            _quoi: socle::forme::NonLue::default(),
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

regles! {
    pub struct MetierDansLaConvention {
        pub annexes: Vec<MetierDansLAnnexe>,
        #[serde(skip)]
        pub generales: Vec<RubriqueDUnPersonnel>,
    }
    designe {
        pub metiers: Vec<crate::emplois::CodeEmploi>,
    }
}

regles! {
    pub struct MetierDansLAnnexe {
        pub rubriques: Vec<RubriqueDeLAnnexe>,
    }
    designe {
        pub annexe: PartieDeLaConvention,
        pub nom: Libelle,
    }
}

regles! {
    pub struct RubriqueDeLAnnexe {
        pub minima: Vec<MinimumDeLAnnexe>,
        #[serde(default, deserialize_with = "regles_ecrites")]
        pub regles: Vec<RegleDeLAnnexe>,
        pub pourcentage: Option<PourcentageReleve>,
        #[serde(skip)]
        pub du_personnel: Vec<RubriqueDUnPersonnel>,
    }
    designe {
        pub rubrique: crate::catalogue::RegleDeRubrique,
        pub nom: Libelle,
        #[serde(skip)]
        pub par_le_personnel_seul: bool,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "MinimumEcrit")]
pub struct MinimumDeLAnnexe {
    pub quoi: String,
    palier: Option<PalierDuMinimum>,
    pub montant: Option<MontantDuMinimum>,
    /// La journee qu'il paie en plusieurs cachets ensemble, quand le texte fixe le minimum de leur somme
    /// (`JourneeEnCachets`). Absente : il paie une unite de sa rubrique.
    pub journee: Option<JourneeEnCachets>,
    /// Ce qu'il attend de la fiche du salarie, quand le texte le fixe a ceux dont la fiche dit une case
    /// (`SiSalarie` : l'echelon que l'employeur attribue a un emploi autre qu'artistique de la CCNEAC, X.4.1,
    /// KALIARTI000026922483). Il peut valoir tant que la fiche ne dit pas autre chose (`peut_valoir`) : une case vide
    /// laisse valoir chacun, et le plus bas se compare. Absente : il vaut pour tout salarie.
    pub si_salarie: Option<SiSalarie>,
    source: Option<crate::source::Fondement>,
}

impl socle::valeur_de_texte::Regle for MinimumDeLAnnexe {}

impl MinimumDeLAnnexe {
    pub fn dit(&self) -> String {
        match &self.montant {
            Some(MontantDuMinimum::DeLAnnexe(MontantRepris { part: Some(p), .. })) => format!("{}, {} du cachet", self.quoi, socle::texte::pourcent(*p)),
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

#[derive(Debug, Clone, Copy, PartialEq)]
enum PalierDuMinimum {
    RepresentationsDuMois(Palier<Cachets>),
    HeuresParSemaineDuContrat(Palier<socle::grandeurs::Par<Heures, socle::grandeurs::Semaines>>),
}

impl ValeurDeTexte for PalierDuMinimum {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PalierDuMinimum, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Ecrit {
            RepresentationsDuMois(socle::valeur_de_texte::Lue<Palier<Cachets>>),
            HeuresParSemaineDuContrat(socle::valeur_de_texte::Lue<Palier<socle::grandeurs::Par<Heures, socle::grandeurs::Semaines>>>),
        }
        Ok(match Ecrit::deserialize(d)? {
            Ecrit::RepresentationsDuMois(p) => PalierDuMinimum::RepresentationsDuMois(p.0),
            Ecrit::HeuresParSemaineDuContrat(p) => PalierDuMinimum::HeuresParSemaineDuContrat(p.0),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            PalierDuMinimum::RepresentationsDuMois(p) => p.se_lit_dans(texte),
            PalierDuMinimum::HeuresParSemaineDuContrat(p) => p.se_lit_dans(texte),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MinimumEcrit {
    quoi: String,
    palier: Option<socle::valeur_de_texte::Lue<PalierDuMinimum>>,
    montant: Option<MontantDuMinimum>,
    journee: Option<JourneeEnCachets>,
    si_salarie: Option<SiSalarie>,
    source: Option<crate::source::Fondement>,
}

impl TryFrom<MinimumEcrit> for MinimumDeLAnnexe {
    type Error = crate::source::FauteDeSource;
    fn try_from(e: MinimumEcrit) -> Result<Self, crate::source::FauteDeSource> {
        let palier = e.palier.map(|p| p.0);
        let (part, abattement) = match &e.montant {
            Some(MontantDuMinimum::DeLAnnexe(r)) => (r.part, r.abattement),
            _ => (None, None),
        };
        let citations = match &e.source {
            Some(s) => s.citations(),
            None if e.journee.is_some() || matches!(e.montant, None | Some(MontantDuMinimum::DuTarif(_))) => return Err(crate::source::FauteDeSource::SourceIncomplete),
            None => Vec::new(),
        };
        for (champ, dit) in [("palier", palier.est_dite_par(&citations)), ("part", part.est_dite_par(&citations)), ("abattement", abattement.est_dite_par(&citations))] {
            if !dit {
                return Err(crate::source::FauteDeSource::ValeurAbsenteDuTexte(champ));
            }
        }
        Ok(MinimumDeLAnnexe { quoi: e.quoi, palier, montant: e.montant, journee: e.journee, si_salarie: e.si_salarie, source: e.source })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum MontantDuMinimum {
    DeLAnnexe(MontantRepris),
    DuTarif(TarifRepris),
    DUneLigne(LigneReprise),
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MontantRepris {
    pub annexe: PartieDeLaConvention,
    pub montants: CleDeGrille,
    #[serde(default)]
    pub a_l_heure: bool,
    pub part: Option<Taux>,
    pub abattement: Option<Taux>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LigneReprise {
    pub grille: String,
    pub ligne: CleDeGrille,
    #[serde(default)]
    pub a_l_heure: bool,
}

pub fn horaire_du_mensuel(mensuel: Par<Montant, NombreDeMois>, heures: Par<Heures, NombreDeMois>) -> Option<Par<Montant, Heures>> {
    mensuel.sur(heures).map(|horaire| socle::grandeurs::courte(horaire.au_centime()))
}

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
    ParSemaine(socle::grandeurs::Par<Heures, socle::grandeurs::Semaines>),
    NonDites,
}

impl HeuresDuContrat {
    pub fn du_contrat(nature: &crate::natures::Nature, dites: Option<socle::grandeurs::Par<Heures, socle::grandeurs::NombreDeMois>>) -> R<HeuresDuContrat> {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct PhraseDeRegle(Vec<MorceauDePhrase>);

#[derive(Debug, Clone)]
enum MorceauDePhrase {
    Texte(String),
    Montant(PartieDeLaConvention, CleDeGrille),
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
            morceaux.push(MorceauDePhrase::Montant(PartieDeLaConvention::lire(annexe).map_err(|_| faute())?, CleDeGrille::lire(montants).map_err(|_| faute())?));
            reste = suite;
        }
        if reste.contains('}') {
            return Err(faute());
        }
        morceaux.push(MorceauDePhrase::Texte(reste.to_string()));
        Ok(PhraseDeRegle(morceaux))
    }
}

impl socle::valeur_de_texte::Designation for PhraseDeRegle {}

impl PhraseDeRegle {
    /// La phrase, ses montants lus dans `grille` (celle du jour : `grille_au`).
    pub fn dite(&self, grille: &Convention) -> R<String> {
        let mut phrase = String::new();
        for m in &self.0 {
            match m {
                MorceauDePhrase::Texte(t) => phrase.push_str(t),
                MorceauDePhrase::Montant(annexe, cle) => phrase.push_str(&socle::texte::euros(grille.montant_d_une_regle(annexe, cle)?.0.dans_sa_case())),
            }
        }
        Ok(phrase)
    }

    fn textes<'g>(&self, grille: &'g Convention) -> R<Vec<&'g crate::source::Fondement>> {
        let mut textes = Vec::new();
        for m in &self.0 {
            if let MorceauDePhrase::Montant(annexe, cle) = m {
                textes.extend(grille.montant_d_une_regle(annexe, cle)?.1);
            }
        }
        Ok(textes)
    }

    fn mots(&self) -> String {
        self.0.iter().map(|m| if let MorceauDePhrase::Texte(t) = m { t.as_str() } else { " … " }).collect()
    }

    fn a_un_montant(&self) -> bool {
        self.0.iter().any(|m| matches!(m, MorceauDePhrase::Montant(..)))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "RegleEcrite")]
pub struct RegleDeLAnnexe {
    pub dit: PhraseDeRegle,
    source: Option<crate::source::Fondement>,
    pub chome_de_droit: ChomeDeDroit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegleEcrite {
    dit: PhraseDeRegle,
    source: Option<crate::source::Fondement>,
    /// Absente : la regle ne parle pas d'une fete chomee de droit.
    #[serde(default)]
    chome_de_droit: ChomeDeDroit,
}

impl TryFrom<RegleEcrite> for RegleDeLAnnexe {
    type Error = crate::source::FauteDeSource;
    fn try_from(e: RegleEcrite) -> Result<Self, crate::source::FauteDeSource> {
        if e.source.is_none() && !e.dit.a_un_montant() {
            return Err(crate::source::FauteDeSource::SourceIncomplete);
        }
        let mots = e.dit.mots();
        let non_dit = match &e.source {
            Some(s) => s.nombre_non_dit(&mots),
            None => socle::valeur_de_texte::nombre_non_dit(&mots, &[]),
        };
        if let Some(n) = non_dit {
            return Err(crate::source::FauteDeSource::NombreNonDit(n));
        }
        Ok(RegleDeLAnnexe { dit: e.dit, source: e.source, chome_de_droit: e.chome_de_droit })
    }
}

impl socle::valeur_de_texte::Regle for RegleDeLAnnexe {}

impl RegleDeLAnnexe {
    pub fn passages<'a>(&'a self, grille: &'a Convention) -> R<Vec<&'a crate::source::Source>> {
        Ok(self.dit.textes(grille)?.into_iter().chain(&self.source).flat_map(|f| f.sources()).collect())
    }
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
        let mut annexes: Vec<MetierDansLAnnexe> = self.metiers.iter().flatten().filter(|m| m.metiers.contains(code)).flat_map(|m| m.annexes.iter().cloned()).collect();
        if let Some(cl) = classement {
            for (a, annexe) in self.annexes.iter().flatten() {
                let Some(g) = annexe.par_classement.as_ref().and_then(|p| p.get(cl)) else { continue };
                if !annexes.iter().any(|x| x.annexe == *a) {
                    annexes.push(g.pour(a.clone(), g.nom.clone()));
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
                    Some(ou) => grille.nom.precise(ou),
                    None => grille.nom.clone(),
                };
                annexes.push(grille.pour(a.clone(), nom));
            }
            annexes.sort_by(|x, y| x.annexe.cmp(&y.annexe));
        }
        if annexes.is_empty() {
            return None;
        }
        Some(MetierDansLaConvention { metiers: vec![code.clone()], annexes, generales: Vec::new(), _quoi: socle::forme::NonLue::default() })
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

    pub fn mensuel_a_l_heure(&self, mensuel: Par<Montant, NombreDeMois>) -> R<(Par<Montant, Heures>, Par<Heures, NombreDeMois>)> {
        let heures = self.heures_d_un_temps_plein()?;
        Ok((horaire_du_mensuel(mensuel, heures).ok_or_else(|| socle::echec::livree(&BASE, "heures_du_mois"))?, heures))
    }

    pub fn heures_d_un_temps_plein(&self) -> R<Par<Heures, NombreDeMois>> {
        let faute = || socle::echec::livree(&BASE, "heures_du_mois");
        self.heures_du_mois.as_ref().ok_or_else(faute)?.du_mois()?.ok_or_else(faute)
    }

    pub fn au_prix_compare(&self, montant: ParUnite, unite: crate::catalogue::Unite) -> R<ParUnite> {
        match (montant, unite) {
            (ParUnite::Mois(mensuel), crate::catalogue::Unite::Heure) => Ok(ParUnite::Heure(self.mensuel_a_l_heure(mensuel)?.0)),
            _ => Ok(montant),
        }
    }

    pub fn montant_du(&self, m: &MinimumDeLAnnexe, tarifs: Option<&crate::forme_bareme::Tarifs>) -> R<Option<ParUnite>> {
        let r = match &m.montant {
            None => return Ok(None),
            Some(MontantDuMinimum::DuTarif(t)) => return Ok(tarifs.and_then(|x| x.du(t.tarif)).and_then(|n| crate::catalogue::Unite::Forfait.prix(n.montant.montant()))),
            Some(MontantDuMinimum::DUneLigne(l)) => return self.ligne_reprise(l, None).map(|l| Some(l.montant)),
            Some(MontantDuMinimum::DeLAnnexe(r)) => r,
        };
        let Some(imprime) = self.montant_de_la_partie(&r.annexe, &r.montants)?.prix else { return Ok(None) };
        let entier = match r.a_l_heure {
            true => ParUnite::Heure(self.mensuel_a_l_heure(self.mensuel_de_la_partie(&r.annexe, &r.montants)?.0)?.0),
            false => imprime,
        };
        let partie = match r.part {
            Some(part) => entier.fois_taux(part).au_centime(),
            None => entier,
        };
        Ok(Some(abattu(partie, r.abattement)))
    }

    fn montant_de_la_partie(&self, partie: &PartieDeLaConvention, cle: &CleDeGrille) -> R<MontantLu<'_>> {
        let montants = if *partie == CLAUSES_COMMUNES {
            self.clauses_communes.as_ref().map(|c| &c.montants)
        } else {
            self.annexes.as_ref().and_then(|a| a.get(partie)).and_then(|a| a.montants.as_ref())
        };
        montants.and_then(|x| x.du(cle)).ok_or_else(|| socle::echec::livree(&BASE, &format!("{}.montants.{}", partie, cle)))
    }

    pub(crate) fn mensuel_de_la_partie(&self, partie: &PartieDeLaConvention, cle: &CleDeGrille) -> R<(Par<Montant, NombreDeMois>, Vec<&crate::source::Fondement>)> {
        let m = self.montant_de_la_partie(partie, cle)?;
        let mensuel = m.prix.and_then(ParUnite::par_mois).ok_or_else(|| socle::echec::livree(&BASE, &format!("{}.montants.mois.{}", partie, cle)))?;
        Ok((mensuel, m.textes()))
    }

    fn montant_d_une_regle(&self, partie: &PartieDeLaConvention, cle: &CleDeGrille) -> R<(ParUnite, Vec<&crate::source::Fondement>)> {
        let m = self.montant_de_la_partie(partie, cle)?;
        Ok((m.prix.ok_or_else(|| socle::echec::livree(&BASE, &format!("{}.montants.{}", partie, cle)))?, m.textes()))
    }

    pub fn passages_du_minimum<'a>(&'a self, m: &'a MinimumDeLAnnexe, salarie: Option<SalarieLu>) -> R<Vec<&'a crate::source::Source>> {
        let du_montant = match &m.montant {
            None | Some(MontantDuMinimum::DuTarif(_)) => Vec::new(),
            Some(MontantDuMinimum::DUneLigne(l)) => self.ligne_reprise(l, salarie)?.textes,
            Some(MontantDuMinimum::DeLAnnexe(r)) => self.montant_de_la_partie(&r.annexe, &r.montants)?.textes(),
        };
        Ok(du_montant.into_iter().chain(&m.source).flat_map(|f| f.sources()).collect())
    }

    pub fn texte_du_minimum(&self, m: &MinimumDeLAnnexe) -> R<Option<&MotsDuTexte>> {
        match &m.montant {
            Some(MontantDuMinimum::DeLAnnexe(r)) => Ok(self.montant_de_la_partie(&r.annexe, &r.montants)?.ligne.fixe_par.as_ref()),
            _ => Ok(None),
        }
    }

    pub fn abattements_du(&self, m: &MinimumDeLAnnexe) -> impl Iterator<Item = &AbattementDUneCategorie> {
        let partie = match &m.montant {
            Some(MontantDuMinimum::DeLAnnexe(r)) => Some(&r.annexe),
            _ => None,
        };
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
    pub fn montant_pour(&self, m: &MinimumDeLAnnexe, salarie: Option<SalarieLu>, tarifs: Option<&crate::forme_bareme::Tarifs>) -> R<Option<(ParUnite, Option<&AbattementDUneCategorie>)>> {
        let montant = match &m.montant {
            Some(MontantDuMinimum::DUneLigne(l)) => Some(self.ligne_reprise(l, salarie)?.montant),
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
            (Some(MontantDuMinimum::DUneLigne(l)), Some(_)) => Ok(self.ligne_reprise(l, salarie)?.majorees),
            _ => Ok(Vec::new()),
        }
    }

    /// LA GRILLE QUI PORTE LA LIGNE QU'UN MINIMUM REPREND (`l`), dans cette grille de la convention (la base, ou un
    /// accord) : la grille de ce nom, quand elle a cette ligne ; rien sinon. Une ligne que seule une grille porte ne vaut
    /// qu'aux jours ou cette grille lie la compagnie (`MinimumDeLAnnexe::peut_valoir`).
    pub fn grille_de_la_ligne(&self, l: &LigneReprise) -> Option<&Grille> {
        self.grilles.iter().flatten().find(|g| g.nom.as_str() == l.grille).filter(|g| g.classements().contains(&l.ligne.as_str()))
    }

    fn ligne_reprise(&self, l: &LigneReprise, salarie: Option<SalarieLu>) -> R<LigneLue<'_>> {
        let absente = || socle::echec::livree(&BASE, &format!("grilles.{}, la ligne {}", l.grille, l.ligne));
        let grille = self.grille_de_la_ligne(l).ok_or_else(absente)?;
        let LigneDeGrille { montant, majorees, mut textes, .. } = grille.lignes_pour(salarie)?.into_iter().find(|x| x.cle == l.ligne.as_str()).ok_or_else(absente)?;
        let majorees = majorees.into_iter().map(ToString::to_string).collect();
        if !l.a_l_heure {
            return Ok(LigneLue { montant, majorees, textes });
        }
        let (horaire, _) = grille.a_l_heure(montant)?.ok_or_else(|| socle::echec::livree(&BASE, &format!("grilles.{}.heures", l.grille)))?;
        textes.extend(grille.heures.as_ref().map(HeuresDeLaValeur::source));
        Ok(LigneLue { montant: ParUnite::Heure(horaire), majorees, textes })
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
        let libelle = self.annexes.as_ref().and_then(|a| a.get(p)).and_then(|a| a.libelle.as_ref()).ok_or_else(|| socle::echec::livree(&BASE, &format!("annexes.{}", p)))?;
        Ok(libelle.to_string())
    }
}

struct LigneLue<'g> {
    montant: ParUnite,
    majorees: Vec<String>,
    textes: Vec<&'g crate::source::Fondement>,
}

fn abattu(montant: ParUnite, abattement: Option<socle::grandeurs::Taux>) -> ParUnite {
    match abattement {
        Some(a) => montant.fois_taux(socle::grandeurs::Taux::CENT_POUR_CENT - a).au_centime(),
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

    pub fn rubriques_d_une_ligne(
        &self,
        code: &crate::catalogue::RegleDeRubrique,
        unite: crate::catalogue::Unite,
        catalogue: &[crate::catalogue::Rubrique],
        c: &Convention,
    ) -> R<Vec<&RubriqueDeLAnnexe>> {
        use crate::catalogue::Unite;
        let unite_de = |regle: &crate::catalogue::RegleDeRubrique| catalogue.iter().find(|r| r.regle() == *regle).map(|r| r.unite);
        let a_l_heure = unite == Unite::Heure;
        let ramenee = a_l_heure && unite_de(code) != Some(Unite::Heure);
        let en_heures = self.rubriques.iter().any(|r| !r.minima.is_empty() && unite_de(&r.rubrique) == Some(Unite::Heure));
        let mut comparees = Vec::new();
        for r in &self.rubriques {
            let Some(sienne) = unite_de(&r.rubrique) else { continue };
            let comparee = match ramenee {
                true if en_heures => sienne == Unite::Heure,
                true => r.rubrique == *code,
                false => r.rubrique == *code || a_l_heure && (sienne == Unite::Heure || r.au_taux_horaire(c)?),
            };
            if comparee {
                comparees.push(r);
            }
        }
        Ok(comparees)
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
    ) -> R<LePlusBas<'a, (&'a RubriqueDeLAnnexe, &'a MinimumDeLAnnexe, ParUnite, Option<&'c AbattementDUneCategorie>)>> {
        if let Some((_, m)) = self.journees_qui_peuvent_valoir(cachets, compte, fiche, c).find(|(_, m)| m.selon_le_palier(compte) == SelonLePalier::NeSeComptePas) {
            return Ok(LePlusBas::NeSeComptePas(m));
        }
        let mut le_plus_bas: Option<(&RubriqueDeLAnnexe, &MinimumDeLAnnexe, ParUnite, Option<&AbattementDUneCategorie>)> = None;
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
    pub fn peut_valoir(&self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue>, c: &Convention) -> bool {
        self.selon_le_palier(compte) != SelonLePalier::NeVautPas && self.peut_valoir_hors_palier(compte, fiche, c)
    }

    fn peut_valoir_hors_palier(&self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue>, c: &Convention) -> bool {
        let par_la_fiche = self.si_salarie.as_ref().is_none_or(|si| fiche.is_none_or(|f| f(si) != Some(false)));
        let par_la_ligne = match &self.montant {
            Some(MontantDuMinimum::DUneLigne(l)) => match c.grille_de_la_ligne(l) {
                Some(g) => compte.is_none_or(|x| g.population.is_none_or(|p| p == x.population)),
                None => false,
            },
            _ => true,
        };
        par_la_fiche && par_la_ligne
    }

    fn compte_les_heures_du_contrat(&self) -> bool {
        matches!(self.palier, Some(PalierDuMinimum::HeuresParSemaineDuContrat(_)))
    }

    /// EXISTE-T-IL DANS LA GRILLE `c` ? Un minimum qui reprend une ligne n'existe qu'aux jours de la grille qui la porte
    /// (`Convention::grille_de_la_ligne`) ; un autre, toujours.
    pub fn existe_dans(&self, c: &Convention) -> bool {
        match &self.montant {
            Some(MontantDuMinimum::DUneLigne(l)) => c.grille_de_la_ligne(l).is_some(),
            _ => true,
        }
    }

    fn selon_le_palier(&self, compte: Option<&CompteDuMois>) -> SelonLePalier {
        let dans = |oui: bool| if oui { SelonLePalier::Vaut } else { SelonLePalier::NeVautPas };
        match (self.palier, compte) {
            (Some(PalierDuMinimum::HeuresParSemaineDuContrat(b)), Some(c)) => match c.heures_du_contrat {
                HeuresDuContrat::ParSemaine(h) => dans(b.contient(h)),
                HeuresDuContrat::NonDites => SelonLePalier::NeSeComptePas,
            },
            (Some(PalierDuMinimum::HeuresParSemaineDuContrat(_)), None) => SelonLePalier::NeSeComptePas,
            (None, _) | (Some(_), None) => SelonLePalier::Vaut,
            (Some(PalierDuMinimum::RepresentationsDuMois(b)), Some(c)) => dans(b.contient(if c.representations > Cachets::UN { c.representations } else { Cachets::UN })),
        }
    }
}

impl RubriqueDeLAnnexe {
    /// Ses regles, celles que l'annexe fixe au metier puis celles qu'elle fixe a chaque personnel dont il est
    /// (`du_personnel`).
    pub fn toutes_les_regles(&self) -> impl Iterator<Item = &RegleDeLAnnexe> {
        self.regles.iter().chain(self.du_personnel.iter().flat_map(|p| &p.regles))
    }

    pub fn compte_les_representations(&self) -> bool {
        self.minima.iter().any(|m| matches!(m.palier, Some(PalierDuMinimum::RepresentationsDuMois(_))))
    }

    /// LE PREMIER DE SES MINIMUMS D'UNE UNITE dont le palier ne se compte pas pour ce que le salarie compte (`compte` : les
    /// heures par semaine d'un contrat qui ne les dit pas, `HeuresDuContrat::NonDites`), parmi ceux que sa fiche laisse
    /// valoir (`fiche`), dans la convention `c` ; ou rien. Tant qu'il y en a un, le plus bas ne se sait pas
    /// (`minimum_pour` n'en choisit aucun), et qui compare le dit (`engagement::minima`, l'avertissement).
    pub fn palier_qui_ne_se_compte_pas<'a>(&'a self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue<'a>>, c: &Convention) -> Option<&'a MinimumDeLAnnexe> {
        self.minima_qui_peuvent_valoir(compte, fiche, c).find(|m| m.selon_le_palier(compte) == SelonLePalier::NeSeComptePas)
    }

    pub fn hors_de_ses_paliers(&self, compte: Option<&CompteDuMois>) -> bool {
        let mut des_heures = self.minima.iter().filter(|m| m.compte_les_heures_du_contrat()).peekable();
        des_heures.peek().is_some() && des_heures.all(|m| m.selon_le_palier(compte) == SelonLePalier::NeVautPas)
    }

    pub fn minima_qui_peuvent_valoir<'a>(&'a self, compte: Option<&CompteDuMois>, fiche: Option<FicheLue<'a>>, c: &Convention) -> impl Iterator<Item = &'a MinimumDeLAnnexe> {
        let compte = compte.copied();
        let hors_des_paliers = self.hors_de_ses_paliers(compte.as_ref());
        let siens: Vec<&'a MinimumDeLAnnexe> = self
            .minima
            .iter()
            .filter(|m| m.journee.is_none())
            .filter(|m| m.peut_valoir(compte.as_ref(), fiche, c) || (hors_des_paliers && m.compte_les_heures_du_contrat() && m.peut_valoir_hors_palier(compte.as_ref(), fiche, c)))
            .collect();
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
    ) -> R<LePlusBas<'a, (&'a MinimumDeLAnnexe, ParUnite, Option<&'c AbattementDUneCategorie>)>> {
        if let Some(m) = self.palier_qui_ne_se_compte_pas(compte, fiche, c) {
            return Ok(LePlusBas::NeSeComptePas(m));
        }
        let mut le_plus_bas: Option<(&'a MinimumDeLAnnexe, ParUnite, Option<&'c AbattementDUneCategorie>)> = None;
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

    fn au_taux_horaire(&self, c: &Convention) -> R<bool> {
        for m in &self.minima {
            if matches!(m.montant, Some(MontantDuMinimum::DeLAnnexe(_))) && matches!(c.montant_du(m, None)?, Some(ParUnite::Heure(_))) {
                return Ok(true);
            }
        }
        Ok(false)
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

regles! {
    pub struct Annexe {
        pub source: Option<crate::source::Fondement>,
        pub montants: Option<Montants>,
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
    designe {
        pub libelle: Option<Libelle>,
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
    let lues: Option<Vec<RubriqueDeGenres>> = une_au_moins(d, "`a_des_genres` nomme une rubrique au moins ; une annexe qui n'en a aucune ne l'écrit pas")?;
    for g in lues.iter().flatten().flat_map(|r| &r.regles) {
        let mots = g.dit.mots();
        if let Some(n) = g.citations.iter().find_map(|c| c.source.nombre_non_dit(&mots)) {
            return Err(serde::de::Error::custom(crate::source::FauteDeSource::NombreNonDit(n)));
        }
    }
    Ok(lues)
}

/// La lecture des abattements d'une partie (`Annexe::abattements`) : un au moins (une partie qui n'en fixe aucun ne les
/// ecrit pas).
fn abattements_ecrits<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<AbattementDUneCategorie>>, D::Error> {
    une_au_moins(d, "`abattements` nomme un abattement au moins ; une partie qui n'en fixe aucun ne l'écrit pas")
}

regle! {
    pub struct AbattementDUneCategorie {
        pub taux: Taux,
    }
    designe {
        pub categorie: Libelle,
        pub si_salarie: SiSalarie,
    }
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

regle! {
    pub struct MontantDeLAnnexe {
        pub montant: Option<MontantDUneCase>,
        pub fixe_par: Option<MotsDuTexte>,
    }
}

type LignesDUneAnnexe = BTreeMap<CleDeGrille, MontantDeLAnnexe>;

regles! {
    pub struct MontantsParUnite {
        pub cachet: Option<Vec<TableauDeSalaires<Cachets, LignesDUneAnnexe>>>,
        pub heure: Option<Vec<TableauDeSalaires<Heures, LignesDUneAnnexe>>>,
        pub jour: Option<Vec<TableauDeSalaires<Jours, LignesDUneAnnexe>>>,
        pub mois: Option<Vec<TableauDeSalaires<NombreDeMois, LignesDUneAnnexe>>>,
        pub service: Option<Vec<TableauDeSalaires<Services, LignesDUneAnnexe>>>,
        pub forfait: Option<LignesDUneAnnexe>,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "MontantsParUnite")]
pub struct Montants(MontantsParUnite);

impl socle::valeur_de_texte::Regle for Montants {}

struct MontantLu<'g> {
    prix: Option<ParUnite>,
    ligne: &'g MontantDeLAnnexe,
    en_tete: Option<&'g crate::source::Fondement>,
}

impl<'g> MontantLu<'g> {
    fn textes(&self) -> Vec<&'g crate::source::Fondement> {
        std::iter::once(&self.ligne.source).chain(self.en_tete).collect()
    }
}

impl TryFrom<MontantsParUnite> for Montants {
    type Error = String;

    fn try_from(m: MontantsParUnite) -> Result<Montants, String> {
        fn cles<'m, B: Unique>(t: Option<&'m Vec<TableauDeSalaires<B, LignesDUneAnnexe>>>) -> Result<Vec<&'m CleDeGrille>, String> {
            let lignes = || t.into_iter().flatten().flat_map(|t| &t.lignes);
            let autre = |l: &MontantDeLAnnexe| l.montant.is_some_and(|m| !m.peut_etre_d_un_tableau_de::<B>(&l.source.citations()));
            match lignes().find(|(_, l)| autre(l)) {
                Some((cle, _)) => Err(format!("la ligne de {} dit le prix d'une autre unité que « {} »", cle, B::MOT)),
                None => Ok(lignes().map(|(cle, _)| cle).collect()),
            }
        }
        let toutes = [cles(m.cachet.as_ref())?, cles(m.heure.as_ref())?, cles(m.jour.as_ref())?, cles(m.mois.as_ref())?, cles(m.service.as_ref())?, m.forfait.iter().flatten().map(|(c, _)| c).collect()].concat();
        let mut vues = BTreeSet::new();
        if let Some(cle) = toutes.into_iter().find(|c| !vues.insert(*c)) {
            return Err(format!("{} est dans deux tableaux", cle));
        }
        Ok(Montants(m))
    }
}

impl Montants {
    fn du(&self, cle: &CleDeGrille) -> Option<MontantLu<'_>> {
        fn dans<'g, B: Unique>(t: Option<&'g Vec<TableauDeSalaires<B, LignesDUneAnnexe>>>, cle: &CleDeGrille, prix: fn(Par<Montant, B>) -> ParUnite) -> Option<MontantLu<'g>> {
            let (t, ligne) = t?.iter().find_map(|t| Some((t, t.lignes.get(cle)?)))?;
            Some(MontantLu { prix: ligne.montant.map(|m| prix(m.du_tableau(t.en_tete.prix_de))), ligne, en_tete: Some(&t.en_tete.source) })
        }
        let m = &self.0;
        let forfait = || {
            let ligne = m.forfait.as_ref()?.get(cle)?;
            Some(MontantLu { prix: ligne.montant.and_then(|x| crate::catalogue::Unite::Forfait.prix(x.montant())), ligne, en_tete: None })
        };
        dans(m.cachet.as_ref(), cle, ParUnite::Cachet)
            .or_else(|| dans(m.heure.as_ref(), cle, ParUnite::Heure))
            .or_else(|| dans(m.jour.as_ref(), cle, ParUnite::Jour))
            .or_else(|| dans(m.mois.as_ref(), cle, ParUnite::Mois))
            .or_else(|| dans(m.service.as_ref(), cle, ParUnite::Service))
            .or_else(forfait)
    }
}

regles! {
    /// Les clauses communes de la 3090 : les montants de leur grille technique, que cette grille par niveau reprend
    /// (absente d'un accord de salaires, qui ne porte que les montants), et la grille mensuelle des administratifs.
    pub struct ClausesCommunes {
        pub montants: Montants,
        pub techniciens: Option<ParNiveau<NiveauDeLaGrille>>,
        pub administratifs_mensuel_echelons: TableauDeSalaires<NombreDeMois, ParNiveau<Echelons>>,
    }
}

regle! {
    pub struct EnTete<B: Unique> {
        pub prix_de: PrixDe<B>,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "L: Deserialize<'de>"))]
pub struct TableauDeSalaires<B: Unique, L> {
    pub en_tete: EnTete<B>,
    pub lignes: L,
}

impl<B: Unique, L: socle::valeur_de_texte::Regle> socle::valeur_de_texte::Regle for TableauDeSalaires<B, L> {}

regle! {
    pub struct Echelons {
        pub montants: Vec<MontantDUneCase>,
    }
}

regles! {
    pub struct NiveauDeLaGrille {
        pub rubriques: Vec<RubriqueDeLAnnexe>,
    }
    designe {
        pub nom: Libelle,
    }
}

impl NiveauDeLaGrille {
    fn pour(&self, annexe: PartieDeLaConvention, nom: Libelle) -> MetierDansLAnnexe {
        MetierDansLAnnexe { annexe, nom, rubriques: self.rubriques.clone(), _quoi: socle::forme::NonLue::default() }
    }
}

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
}

impl<T: socle::valeur_de_texte::Regle> socle::valeur_de_texte::Regle for ParNiveau<T> {}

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

regles! {
    pub struct GrilleRevalorisee {
        pub en_tete_cddu: EnTete<Semaines>,
        pub en_tete_cdi: EnTete<NombreDeMois>,
        pub lignes: ParLigne<FonctionRevalorisee>,
        pub cddu: Vec<Revalorisation<Semaines>>,
        pub fiction: Vec<Revalorisation<Semaines>>,
        pub flux: Vec<Revalorisation<Semaines>>,
        pub autre: Vec<Revalorisation<Semaines>>,
        pub cdi: Vec<Revalorisation<NombreDeMois>>,
    }
}

regles! {
    pub struct FonctionRevalorisee {
        pub cddu: Option<MontantDeLaGrille>,
        pub cddu_ensuite: Option<LigneReecrite>,
        pub fiction: Option<crate::source::Fondement>,
        pub flux: Option<crate::source::Fondement>,
        pub cdi: Option<MontantDeLaGrille>,
        pub cdi_ensuite: Option<LigneReecrite>,
    }
}

regles! {
    pub struct Revalorisation<B: Unique> {
        pub depuis: DepuisLe,
        pub taux: Vec<TauxDUneTranche<B>>,
    }
}

regle! {
    pub struct DepuisLe {
        pub jour: Jour,
    }
}

regle! {
    pub struct TauxDUneTranche<B: Unique> {
        pub salaire: Option<Borne<Par<Montant, B>>>,
        pub taux: Taux,
        pub au_moins: Option<Par<Montant, B>>,
    }
}

impl<B: Unique> Revalorisation<B> {
    fn la_tranche(&self, montant: Par<Montant, B>) -> Option<&TauxDUneTranche<B>> {
        self.taux.iter().find(|t| t.salaire.is_none_or(|b| b.retient(montant)))
    }
}

impl<B: Unique> TauxDUneTranche<B> {
    fn de(&self, montant: Par<Montant, B>) -> Par<Montant, B> {
        let revalorise = montant.fois_taux(Taux::CENT_POUR_CENT + self.taux);
        match self.au_moins {
            Some(plancher) if revalorise < plancher => plancher,
            _ => revalorise,
        }
    }
}

#[derive(Clone)]
pub struct MontantDuJour<'a, B> {
    pub montant: Par<Montant, B>,
    pub textes: Vec<&'a crate::source::Fondement>,
}

impl GrilleRevalorisee {
    pub fn connait(&self, fonction: &CleDeGrille) -> bool {
        self.lignes.la_ligne(fonction.as_str()).is_some()
    }

    fn ecrit<'r>(premier: Option<&'r MontantDeLaGrille>, ensuite: Option<&'r LigneReecrite>, jour: Jour) -> Option<(&'r MontantDeLaGrille, Option<Jour>)> {
        match ensuite.filter(|e| e.depuis.jour <= jour) {
            Some(e) => Some((&e.ligne, Some(e.depuis.jour))),
            None => premier.map(|p| (p, None)),
        }
    }

    fn revalorise<'r, B: Unique + 'static>(en_tete: &'r EnTete<B>, (ligne, ecrit): (&'r MontantDeLaGrille, Option<Jour>), liste: Option<&'r crate::source::Fondement>, jour: Jour, toutes: impl Iterator<Item = &'r Revalorisation<B>>) -> MontantDuJour<'r, B> {
        let mut montant = ligne.montant.du_tableau(en_tete.prix_de);
        let mut textes: Vec<&crate::source::Fondement> = [&ligne.source, &en_tete.source].into_iter().chain(liste).collect();
        for r in toutes.filter(|r| r.depuis.jour <= jour && ecrit.is_none_or(|e| r.depuis.jour > e)) {
            if let Some(taux) = r.la_tranche(montant) {
                montant = taux.de(montant);
                textes.push(&taux.source);
            }
        }
        MontantDuJour { montant: montant.au_centime(), textes }
    }

    pub fn la_semaine(&self, fonction: &CleDeGrille, genre: crate::fiche::GenreAudiovisuel, jour: Jour) -> Option<MontantDuJour<'_, Semaines>> {
        use crate::fiche::GenreAudiovisuel as Genre;
        let ligne = self.lignes.la_ligne(fonction.as_str())?;
        let (liste, du_genre): (_, &[Revalorisation<Semaines>]) = match (genre, &ligne.fiction, &ligne.flux) {
            (Genre::Fiction, Some(liste), _) => (Some(liste), &self.fiction),
            (Genre::Flux, _, Some(liste)) => (Some(liste), &self.flux),
            (Genre::Fiction | Genre::Flux | Genre::Autre, _, _) => (None, &[]),
        };
        let ecrit = GrilleRevalorisee::ecrit(ligne.cddu.as_ref(), ligne.cddu_ensuite.as_ref(), jour)?;
        Some(GrilleRevalorisee::revalorise(&self.en_tete_cddu, ecrit, liste, jour, self.cddu.iter().chain(du_genre)))
    }

    pub fn la_semaine_au_plus(&self, fonction: &CleDeGrille, jour: Jour) -> Option<MontantDuJour<'_, Semaines>> {
        let ligne = self.lignes.la_ligne(fonction.as_str())?;
        let ecrit = GrilleRevalorisee::ecrit(ligne.cddu.as_ref(), ligne.cddu_ensuite.as_ref(), jour)?;
        Some(GrilleRevalorisee::revalorise(&self.en_tete_cddu, ecrit, None, jour, self.cddu.iter().chain(&self.autre)))
    }

    pub fn le_mois(&self, fonction: &CleDeGrille, jour: Jour) -> Option<MontantDuJour<'_, NombreDeMois>> {
        let ligne = self.lignes.la_ligne(fonction.as_str())?;
        let ecrit = GrilleRevalorisee::ecrit(ligne.cdi.as_ref(), ligne.cdi_ensuite.as_ref(), jour)?;
        Some(GrilleRevalorisee::revalorise(&self.en_tete_cdi, ecrit, None, jour, self.cdi.iter()))
    }
}

regles! {
    pub struct SemaineDuCinema {
        pub en_tete: EnTete<Semaines>,
        pub lignes: ParLigne<SemaineDUneFonction>,
        pub creees: FonctionsCreees,
        pub heures: HeuresEtMajorees,
        pub annexe_iii: AnnexeIii,
    }
}

regles! {
    pub struct FonctionsCreees {
        pub depuis: DepuisLe,
        pub lignes: ParLigne<SemaineDUneFonction>,
    }
}

regles! {
    pub struct SemaineDUneFonction {
        pub semaine: MontantDeLaGrille,
        pub ensuite: Option<LigneReecrite>,
    }
}

regles! {
    pub struct LigneReecrite {
        pub depuis: DepuisLe,
        pub ligne: MontantDeLaGrille,
    }
}

regle! {
    pub struct HeuresEtMajorees {
        pub semaine: Heures,
        pub au_taux_de_base: Heures,
        pub majorees: Heures,
        pub majoration: Taux,
    }
}

impl HeuresEtMajorees {
    pub fn payees(&self) -> Heures {
        self.au_taux_de_base + self.majorees + self.majorees.fois_taux(self.majoration)
    }
}

regle! {
    pub struct AnnexeIii {
        pub au_dela: Borne<Montant>,
        pub part: Taux,
    }
}

impl AnnexeIii {
    pub fn garanti(&self, semaine: Montant) -> Montant {
        let socle = self.au_dela.nombre();
        if self.au_dela.retient(semaine) {
            socle + (semaine - socle).fois_taux(self.part)
        } else {
            semaine
        }
    }
}

impl SemaineDuCinema {
    pub fn connait(&self, fonction: &CleDeGrille) -> bool {
        [&self.lignes, &self.creees.lignes].iter().any(|l| l.la_ligne(fonction.as_str()).is_some())
    }

    pub fn la_semaine(&self, fonction: &CleDeGrille, jour: Jour) -> Option<&MontantDeLaGrille> {
        let ligne = match self.lignes.la_ligne(fonction.as_str()) {
            Some(l) => l,
            None if self.creees.depuis.jour <= jour => self.creees.lignes.la_ligne(fonction.as_str())?,
            None => return None,
        };
        Some(match &ligne.ensuite {
            Some(e) if e.depuis.jour <= jour => &e.ligne,
            Some(_) | None => &ligne.semaine,
        })
    }
}

regles! {
    pub struct ArtistesDuCinema {
        pub long: TableauDesArtistes<EngagementAuCinema>,
        pub court: TableauDesArtistes<EngagementAuCinema>,
        pub complement: TableauDesArtistes<ParLigne<EngagementAuCinema>>,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableauDesArtistes<L> {
    pub en_tete_journee: EnTete<Cachets>,
    pub en_tete_semaine: EnTete<Semaines>,
    pub lignes: L,
}

impl<L: socle::valeur_de_texte::Regle> socle::valeur_de_texte::Regle for TableauDesArtistes<L> {}

regle! {
    pub struct EngagementAuCinema {
        pub journee: MontantDUneCase,
        pub semaine_5j: MontantDUneCase,
        pub semaine_6j: MontantDUneCase,
    }
}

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
    pub struct Grille {
        pub en_tete: EnTeteDUneGrille,
        pub valeurs: ValeursDeLaGrille,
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

regle! {
    pub struct EnTeteDUneGrille {
        pub unite: crate::catalogue::Unite,
    }
}

regles! {
    pub enum ValeursDeLaGrille {
        Montants(GrilleDeMontants),
        Indices(GrilleAIndices),
    }
}

regles! {
    pub struct GrilleDeMontants {
        pub lignes: ParLigne<MontantDeLaGrille>,
        pub majorations: Option<Vec<MajorationDesMontants>>,
    }
}

regle! {
    pub struct MontantDeLaGrille {
        pub montant: MontantDUneCase,
    }
    designe {
        pub niveau: Option<CleDeGrille>,
    }
}

regles! {
    pub struct MajorationDesMontants {
        pub quand: QuandMajorer,
        pub montants: ParLigne<MontantDeLaGrille>,
    }
}

regle! {
    pub struct QuandMajorer {
        pub dit: MotsDuTexte,
        pub anciennete: Option<Borne<Duree<EnMois>>>,
    }
    designe {
        pub depuis: Option<ChampDAnciennete>,
        pub si_entreprise: Option<SiEntreprise>,
        pub si_salarie: Option<SiSalarie>,
    }
}

regles! {
    pub struct GrilleAIndices {
        pub formule: PointsDeValeurA,
        pub valeur: ValeurDuPoint,
        pub lignes: ParLigne<IndiceDeLaFonction>,
        pub majorations: Option<Vec<MajorationEnPoints>>,
    }
}

regle! {
    pub struct PointsDeValeurA {
        pub points: Points,
    }
}

regle! {
    pub struct ValeurDuPoint {
        pub a: Par<Montant, Points>,
        pub b: Par<Montant, Points>,
    }
}

regle! {
    pub struct IndiceDeLaFonction {
        pub indice: Points,
    }
}

regles! {
    pub struct MajorationEnPoints {
        pub quand: QuandMajorer,
        pub points: Vec<PointsSelonLIndice>,
    }
}

regle! {
    pub struct PointsSelonLIndice {
        pub de: Option<Borne<Points>>,
        pub jusqu_a: Option<Borne<Points>>,
        pub points: Points,
    }
}

regles! {
    pub enum HeuresDeLaValeur {
        DuMois(HeuresDuMois),
        DuMoisParSemaine(HeuresDeLaSemaine),
        DeLUnite(HeuresDeLUnite),
    }
}

regle! {
    pub struct HeuresDuMois {
        pub heures: socle::grandeurs::Par<Heures, socle::grandeurs::NombreDeMois>,
    }
}

regle! {
    pub struct HeuresDeLaSemaine {
        pub heures: socle::grandeurs::Par<Heures, socle::grandeurs::Semaines>,
    }
}

regle! {
    pub struct HeuresDeLUnite {
        pub heures: Heures,
    }
}

regle! {
    pub struct DureeDuContrat {
        pub duree: Borne<Duree<EnJours>>,
    }
}

regle! {
    pub struct AbattementAuPlus {
        pub taux: Taux,
    }
    designe {
        pub motif: Mots,
    }
}

regle! {
    pub struct ForfaitDUneJournee {
        pub paye: Heures,
        pub jusqu_a: Heures,
    }
    designe {
        pub motif: Mots,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ConditionDAnciennete {
    pub champ: ChampDAnciennete,
    pub ans: Borne<Duree<EnMois>>,
}

impl ConditionDAnciennete {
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
    pub derogation_annexe_iii_3097: Option<DerogationAnnexeIii3097>,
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
    pub cinquante_salaries_3241: Option<CinquanteSalaries3241>,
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
    pub experimente_3241: Option<Experimente3241>,
    pub forfait_jours: Option<ForfaitJours>,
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

pub type SalarieLu<'a> = &'a dyn Fn(Conditions) -> R<bool>;

#[derive(Debug, Clone)]
pub struct LigneDeGrille<'g> {
    pub cle: &'g str,
    pub montant: ParUnite,
    pub majorees: Vec<&'g MotsDuTexte>,
    pub textes: Vec<&'g crate::source::Fondement>,
}

impl Grille {
    pub fn lignes_pour(&self, salarie: Option<SalarieLu>) -> R<Vec<LigneDeGrille<'_>>> {
        let mut lignes = match &self.valeurs {
            ValeursDeLaGrille::Montants(g) => g.lignes_pour(salarie, &|case| self.prix(case)),
            ValeursDeLaGrille::Indices(g) => g.lignes_pour(salarie, &|m| self.lu(self.unite().prix_d_une(m))),
        }?;
        for l in &mut lignes {
            l.textes.push(&self.en_tete.source);
        }
        Ok(lignes)
    }

    pub fn unite(&self) -> crate::catalogue::Unite {
        self.en_tete.unite
    }

    fn prix(&self, case: MontantUnitaire) -> R<ParUnite> {
        self.lu(self.unite().prix(case))
    }

    fn lu(&self, prix: Option<ParUnite>) -> R<ParUnite> {
        prix.ok_or_else(|| socle::echec::livree(&BASE, &format!("grilles.{}.unite", self.nom.as_str())))
    }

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

    pub fn conditions_des_majorations(&self) -> Vec<Conditions<'_>> {
        match &self.valeurs {
            ValeursDeLaGrille::Montants(g) => g.majorations.iter().flatten().map(|m| m.quand.conditions()).collect(),
            ValeursDeLaGrille::Indices(g) => g.majorations.iter().flatten().map(|m| m.quand.conditions()).collect(),
        }
    }

    pub fn a_l_heure(&self, montant: ParUnite) -> R<Option<(Par<Montant, Heures>, HeuresPayees)>> {
        let faute = || socle::echec::livree(&BASE, &format!("grilles.{}.heures", self.nom.as_str()));
        match (&self.heures, montant) {
            (Some(HeuresDeLaValeur::DeLUnite(h)), _) => {
                let heures = NonNul::de(h.heures).ok_or_else(faute)?;
                Ok(Some((montant.pour_ses_heures(heures).au_centime(), HeuresPayees::DeLUnite(h.heures))))
            }
            (Some(dites), ParUnite::Mois(mensuel)) => {
                let heures = dites.du_mois()?.ok_or_else(faute)?;
                Ok(Some((horaire_du_mensuel(mensuel, heures).ok_or_else(faute)?, HeuresPayees::DuMois(heures))))
            }
            (Some(_), _) => Err(faute()),
            (None, ParUnite::Heure(horaire)) => Ok(Some((horaire, HeuresPayees::DeLUnite(Heures::UNE)))),
            (None, _) => Ok(None),
        }
    }

    pub fn se_ramene_a_l_heure(&self) -> bool {
        self.heures.is_some() || self.unite() == crate::catalogue::Unite::Heure
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeuresPayees {
    DuMois(Par<Heures, NombreDeMois>),
    DeLUnite(Heures),
}

impl HeuresPayees {
    pub fn dites(self) -> String {
        match self {
            HeuresPayees::DuMois(h) => socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(h)),
            HeuresPayees::DeLUnite(h) => socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(h)),
        }
    }
}

impl HeuresDeLaValeur {
    pub fn du_mois(&self) -> R<Option<Par<Heures, NombreDeMois>>> {
        Ok(match self {
            HeuresDeLaValeur::DuMois(h) => Some(h.heures),
            HeuresDeLaValeur::DuMoisParSemaine(h) => Some(h.heures * crate::grammaire::calculs()?.mesures.mensualisation.semaines_par_mois.par()),
            HeuresDeLaValeur::DeLUnite(_) => None,
        })
    }

    pub fn source(&self) -> &crate::source::Fondement {
        match self {
            HeuresDeLaValeur::DuMois(h) => &h.source,
            HeuresDeLaValeur::DuMoisParSemaine(h) => &h.source,
            HeuresDeLaValeur::DeLUnite(h) => &h.source,
        }
    }
}

impl ForfaitDUneJournee {
    pub fn sur_toutes_ses_heures(&self, horaire: Par<Montant, Heures>) -> R<Par<Montant, Heures>> {
        let toutes = NonNul::de(self.jusqu_a).ok_or_else(|| socle::echec::livree(&BASE, "forfait.jusqu_a"))?;
        Ok((horaire * self.paye).par(toutes).au_centime())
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
    fn lignes_pour(&self, salarie: Option<SalarieLu>, prix: &dyn Fn(MontantUnitaire) -> R<ParUnite>) -> R<Vec<LigneDeGrille<'_>>> {
        let mut retenue = None;
        if let Some(salarie) = salarie {
            for m in self.majorations.iter().flatten() {
                if salarie(m.quand.conditions())? {
                    retenue = Some(m);
                }
            }
        }
        self.lignes
            .iter()
            .map(|(cle, base)| {
                let par_niveau = match &base.niveau {
                    Some(n) => n.as_str(),
                    None => cle,
                };
                let majoree = retenue.and_then(|m| m.montants.la_ligne(par_niveau).map(|x| (m, x)));
                Ok(match majoree {
                    Some((m, x)) => LigneDeGrille { cle, montant: prix(x.montant.montant())?, majorees: vec![&m.quand.dit], textes: vec![&base.source, &x.source, &m.quand.source] },
                    None => LigneDeGrille { cle, montant: prix(base.montant.montant())?, majorees: Vec::new(), textes: vec![&base.source] },
                })
            })
            .collect()
    }
}

impl GrilleAIndices {
    fn salaire(&self, indice: Points) -> Montant {
        let a = if indice > self.formule.points { self.formule.points } else { indice };
        self.valeur.a * a + self.valeur.b * (indice - a)
    }

    fn lignes_pour(&self, salarie: Option<SalarieLu>, prix: &dyn Fn(Montant) -> R<ParUnite>) -> R<Vec<LigneDeGrille<'_>>> {
        let mut retenues: Vec<&MajorationEnPoints> = Vec::new();
        if let Some(salarie) = salarie {
            for m in self.majorations.iter().flatten() {
                if salarie(m.quand.conditions())? {
                    retenues.push(m);
                }
            }
        }
        self.lignes
            .iter()
            .map(|(cle, f)| {
                let mut indice = f.indice;
                let mut textes = vec![&f.source, &self.valeur.source, &self.formule.source];
                let mut majorees = Vec::new();
                for m in &retenues {
                    for p in m.points.iter().filter(|p| p.retient(f.indice)) {
                        indice += p.points;
                        textes.push(&p.source);
                        majorees.push(&m.quand.dit);
                    }
                }
                Ok(LigneDeGrille { cle, montant: prix(self.salaire(indice))?, majorees, textes })
            })
            .collect()
    }
}

impl PointsSelonLIndice {
    fn retient(&self, indice: Points) -> bool {
        self.de.is_none_or(|b| b.retient(indice)) && self.jusqu_a.is_none_or(|b| b.retient(indice))
    }
}

const ILLISIBLE: &str = socle::du_logiciel!("Les minima conventionnels livrés avec le logiciel ne se lisent pas.");

/// LA SEULE LECTURE DE `minima-conventionnels.json`, rangé dans le programme : sa forme, une fois par processus.
pub fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("minima-conventionnels.json"), ILLISIBLE, |mut t: Table| {
        for (idcc, accords) in t.accords.iter_mut() {
            let des_grilles = t.conventions.get(idcc).and_then(|c| c.grilles.as_ref());
            for a in accords {
                for nom in a.grilles_gardees.iter().flatten() {
                    let gardee = des_grilles.into_iter().flatten().find(|g| g.nom == *nom).ok_or_else(|| socle::echec::livree(&BASE, &format!("grilles_gardees.{}", nom.as_str())))?;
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
            let grilles: Vec<&Convention> = std::iter::once(c).chain(t.accords_de(idcc)).collect();
            let mut regles: Vec<&RegleDeLAnnexe> = c.deplacement.iter().flat_map(|d| [&d.quand, &d.paiement]).collect();
            for r in c.metiers.iter().flatten().flat_map(|m| &m.annexes).flat_map(|a| &a.rubriques).chain(niveaux) {
                regles.extend(&r.regles);
                let mut de_la_rubrique = None;
                for m in &r.minima {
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
                    if let Some(prix) = matches!(m.montant, Some(MontantDuMinimum::DeLAnnexe(_))).then(|| c.montant_du(m, None)).transpose()?.flatten() {
                        let attendue = if m.journee.is_some() { crate::catalogue::Unite::Jour } else { *de_la_rubrique.get_or_insert(prix.unite()) };
                        if prix.unite() != attendue {
                            return Err(socle::echec::livree_dite(&BASE, "montant", format!("conventions.{}, {} : {} n'est pas le prix d'un {}", idcc, r.nom, m.dit(), attendue)));
                        }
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
                    phrase.textes(g)?;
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
            let mut nommes = BTreeSet::new();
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
        panic!("{}", e.en_lignes());
    }
}

/// Ce que l'IDCC d'un contrat lit du spectacle : s'il est une emission de television de la 1734 (`emission_tv_1734`),
/// et sa clé (le message de refus le nomme par elle).
pub struct SpectacleDuContrat<'a> {
    pub emission_tv_1734: EmissionTv1734,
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
    if (idcc != crate::fiche::IDCC_2642 && idcc != crate::fiche::IDCC_3241) || !sp.emission_tv_1734.vraie() || sal.statut.dite().is_some_and(|s| *s != crate::fiche::Statut::Artiste) {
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
pub fn plus_bas<T, K: PartialOrd>(v: Vec<T>, valeur: impl Fn(&T) -> K) -> Option<T> {
    let mut mini: Option<(K, T)> = None;
    for x in v {
        let k = valeur(&x);
        if mini.as_ref().is_none_or(|(m, _)| k < *m) {
            mini = Some((k, x));
        }
    }
    mini.map(|(_, x)| x)
}

pub struct Plancher {
    pub montant: ParUnite,
    pub quoi: String,
    pub sources: Vec<crate::source::Source>,
}

pub fn plancher(montant: ParUnite, quoi: String, textes: &[&crate::source::Fondement]) -> Option<Plancher> {
    Some(Plancher { montant, quoi, sources: textes.iter().flat_map(|f| f.sources()).cloned().collect() })
}

impl Table {
    /// La convention `idcc`, si la table la connait.
    pub fn convention(&self, idcc: &crate::fiche::Idcc) -> Option<&Convention> {
        self.conventions.get(idcc)
    }

    pub fn accords_de(&self, idcc: &crate::fiche::Idcc) -> impl DoubleEndedIterator<Item = &Convention> {
        self.accords.get(idcc).into_iter().flatten()
    }

    /// LES ANNEXES QUE LA CASE « ANNEXE DE LA CONVENTION » DE LA FICHE ENTREPRISE ADMET pour la convention `idcc` : celles
    /// que sa table porte (`Convention::annexes`, les six de la 3090, les six de la 3252) ; aucune pour une convention
    /// sans annexes par activite, ou qu'elle ne connait pas, ou sans convention dite. La fiche n'offre qu'elles
    /// (`routes::fiches::rendue`), et l'enregistrement refuse les autres (`routes::fiches::ecriture`).
    pub fn annexes_de(&self, idcc: Option<&crate::fiche::Idcc>) -> Vec<crate::fiche::AnnexeConvention> {
        idcc.and_then(|i| self.convention(i)).and_then(|c| c.annexes.as_ref()).into_iter().flat_map(|a| a.keys()).filter_map(|p| p.annexe()).collect()
    }
}

pub fn accord<'a>(t: &'a Table, id: &AccordDeSalaires) -> Option<&'a Convention> {
    t.accords.values().flatten().find(|a| a.id.as_ref() == Some(id))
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

pub fn lie_depuis(accord: &Convention, organisation: Option<&OrganisationPatronale>, depuis: Jour) -> Option<Jour> {
    if signataire(accord, organisation) {
        return Some(depuis);
    }
    Some(accord.fixee_par.etendu_le?.max(depuis))
}

/// LA GRILLE DE LA CONVENTION `idcc` QUI LIE LA COMPAGNIE AU `jour` : celle du dernier de ses accords (`accords`) dont
/// les minima (`en_vigueur`) la lient a ce jour (`lie_depuis`), avec le jour depuis lequel il la lie ; a defaut, la
/// grille de la convention elle-meme. `None` : la table ne connait pas la convention. Avec elle, la cle des cases du
/// metier (`ParLaGrille`) : seule une grille trouvee les ouvre.
pub fn grille_au<'a>(t: &'a Table, idcc: &crate::fiche::Idcc, organisation: Option<&OrganisationPatronale>, jour: Option<Jour>) -> Option<(&'a Convention, Option<Jour>, ParLaGrille)> {
    let base = t.convention(idcc)?;
    let lie = |a: &'a Convention| {
        let depuis = lie_depuis(a, organisation, a.fixee_par.en_vigueur)?;
        jour.filter(|j| *j >= depuis).map(|_| (a, Some(depuis)))
    };
    let (grille, depuis) = match t.accords_de(idcc).rev().find_map(lie) {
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

#[derive(Debug, Clone, PartialEq)]
pub struct Minimum {
    pub montant: ParUnite,
    pub quoi: String,
    pub sources: Vec<crate::source::Source>,
}
