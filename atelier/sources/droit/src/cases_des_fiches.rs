//! LA TABLE DES CASES DES FICHES (`donnees/champs-base.json`) : une seule source, lue dans sa forme (`Table`), contre celle
//! des fiches (`crate::fiche`). Chaque case y a son libelle, son bloc, ses conditions, et les actes qui l'exigent ;
//! chacune porte, en `note`, son commentaire. Elle vit ici parce qu'un refus qui manque d'une case la nomme comme la
//! page la montre (`crate::fiche::CaseARemplir::manque`), quelle que soit la crate ou il nait. Ce qui normalise et verifie
//! une fiche est `declarations::champs`.

use std::sync::{Arc, OnceLock};

use serde::de::{Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};

use crate::avis::CeQueDitLeI;
use crate::fiche::{
    dit, CaseDeFiche, ChampsEntreprise, ChampsSalarie, ChampsSpectacle, Declaree, FicheSaisie, MotEcrit, NomDeCase, NomDeFiche, Piece, SorteDeCase,
};
use crate::natures::RubriqueDeLaNorme;
use socle::echec::Echec;

type R<T> = Result<T, Echec>;

// ------------------------------------------------------------------ la table

/// CE QUE LA TABLE DIT D'UN TEXTE LIBRE (`texte` dans `champs-base.json`) : la sorte d'une case (`SorteDeCase`) est celle
/// de son type, et un texte libre (`String`) ne dit que `Texte` ; ce que la table en verifie de plus, faute d'un type qui
/// le tienne, est ici : un texte declare (en majuscules sans accents : l'adresse, la commune et l'emploi declares d'un
/// salarie, les noms declares du signataire et des contacts), des chiffres (le code Urssaf, le compte Urssaf,
/// l'affiliation France Travail, le code postal et le matricule d'un salarie, la qualite du contact DSN), du HTML colle
/// (la signature des courriels). Seule une case dont le type dit `Texte` le porte (`ranger`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeTexte {
    Officiel,
    Chiffres,
    Html,
}

impl SorteDeTexte {
    /// La sorte de la case qui le porte.
    fn sorte(self) -> SorteDeCase {
        match self {
            SorteDeTexte::Officiel => SorteDeCase::Officiel,
            SorteDeTexte::Chiffres => SorteDeCase::Chiffres,
            SorteDeTexte::Html => SorteDeCase::Html,
        }
    }
}

/// LA SORTE D'UNE LIGNE DE LA TABLE : celle que le type de sa case declare (`declaree`), ou ce que la ligne dit de plus d'un
/// texte libre (`texte`) ; aucune pour la ligne de l'histoire, qui n'est pas une case.
fn sorte_de(declaree: Option<SorteDeCase>, texte: Option<SorteDeTexte>) -> Option<SorteDeCase> {
    declaree.map(|s| match texte {
        Some(t) => t.sorte(),
        None => s,
    })
}

/// LA LARGEUR D'UNE CASE A L'ECRAN (`largeur` de `champs-base.json`) : toute la ligne, ou la moitie (deux cases cote a
/// cote, le code postal et la commune « comme sur une enveloppe »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Largeur {
    Pleine,
    Demie,
}

crate::source::regle! {
    /// UNE CASE QUI NE S'OUVRE QUE SI UNE AUTRE EST TROP LONGUE (`si_plus_long` de `champs-base.json`) : le complement
    /// d'adresse, quand l'adresse tapee (`case`) depasse ce que la declaration admet, ou quand il est deja dit.
    pub struct PlusLong {
        pub longueur: LongueurDeLaNorme,
    }
    designe {
        pub case: CaseDeFiche,
    }
}

/// LE PLUS DE CARACTERES QU'UNE RUBRIQUE DE LA DSN ADMET, comme le cahier technique l'ecrit : « X [1,50] », 50.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LongueurDeLaNorme(usize);

impl socle::valeur_de_texte::ValeurDeTexte for LongueurDeLaNorme {
    fn lue<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        usize::deserialize(d).map(LongueurDeLaNorme)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.contains(&format!(",{}]", self.0))
    }
}

/// UNE CASE A COCHER FERMEE POUR L'INSTANT (`fermee` de `champs-base.json`) : la chose existe et arrive, mais ne s'ouvre
/// pas encore. Dans une compagnie reelle (une fictive la garde ouverte : `routes::fiches::ecriture::fermee`), la case se
/// montre grisee, ne se coche pas, et dit pourquoi (la phrase de la table) ; l'ecriture qui la cocherait se refuse avec
/// la meme phrase. Ce qu'une fiche en ecrit deja se lit toujours.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct CaseFermee(String);

impl CaseFermee {
    /// Pourquoi elle est fermee, tel que la case le dit au survol et que le refus le redit.
    pub fn pourquoi(&self) -> &str {
        &self.0
    }
}


/// Ce que l'ecran dit de chaque valeur d'une liste de choix (`libelles`, `""` : la ligne vide), dans l'ordre de la table.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Libelles(#[serde(serialize_with = "socle::ecriture::en_ordre")] pub Vec<(String, String)>);

impl<'de> Deserialize<'de> for Libelles {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        socle::forme::en_ordre(d).map(Libelles)
    }
}

impl Libelles {
    /// Le libelle de la valeur `valeur`, s'il est dit.
    pub fn de(&self, valeur: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == valeur).map(|(_, l)| l.as_str())
    }
}

/// UNE CONDITION DE `champs-base.json` (`si`, `si_entreprise`, `exige_si`) : chaque cle de la fiche vaut l'une des valeurs
/// listees, `"*"` admettant toute valeur non vide (et pas `false`) ; une liste de conditions est remplie quand l'une l'est.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Condition {
    Toutes(#[serde(serialize_with = "socle::ecriture::en_ordre")] Vec<(NomDeCase, Vec<String>)>),
    UneDe(Vec<Condition>),
}

/// LE CHEMIN D'UNE CASE DANS SA STRUCTURE (`champs` d'une ligne de la table) : `taux.t1_cadre`, la case `t1_cadre` du
/// bloc `taux`. Chaque nom est celui d'une case declaree (`NomDeCase`) ; un chemin que la forme de sa structure ne porte
/// pas refuse la lecture de la table (`ranger`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chemin {
    pub devant: Vec<NomDeCase>,
    pub nom: NomDeCase,
}

impl Chemin {
    /// Le chemin d'une case seule, hors de tout bloc.
    pub fn de(nom: impl Into<NomDeCase>) -> Chemin {
        Chemin { devant: Vec::new(), nom: nom.into() }
    }

    /// La case, si le chemin n'a qu'elle.
    pub fn seul(&self) -> Option<NomDeCase> {
        self.devant.is_empty().then_some(self.nom)
    }

    /// Ses noms, du bloc a la case.
    pub fn noms(&self) -> impl Iterator<Item = NomDeCase> + '_ {
        self.devant.iter().copied().chain(std::iter::once(self.nom))
    }

    /// Le chemin de la case `nom` sous celui-ci.
    pub fn sous(&self, nom: NomDeCase) -> Chemin {
        Chemin { devant: self.noms().collect(), nom }
    }
}

impl std::fmt::Display for Chemin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for n in &self.devant {
            write!(f, "{}.", n)?;
        }
        write!(f, "{}", self.nom)
    }
}

/// LE CHEMIN D'UNE CASE DANS SA FICHE : son champ (une case de ses pieces ou non), et, s'il est une structure, le chemin
/// de la case dans elle (`signataire.fonction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheminDeFiche {
    pub champ: CaseDeFiche,
    pub dans: Option<Chemin>,
}

impl CheminDeFiche {
    /// Le chemin du champ seul.
    pub fn de(champ: impl Into<CaseDeFiche>) -> CheminDeFiche {
        CheminDeFiche { champ: champ.into(), dans: None }
    }

    /// Le champ, si le chemin n'a que lui.
    pub fn seul(&self) -> Option<CaseDeFiche> {
        self.dans.is_none().then_some(self.champ)
    }
}

impl std::fmt::Display for CheminDeFiche {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.dans {
            Some(d) => write!(f, "{}.{}", self.champ, d),
            None => write!(f, "{}", self.champ),
        }
    }
}

/// Ecrit par son texte (`signataire.fonction`), ce que la page lit.
impl Serialize for CheminDeFiche {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl Serialize for Chemin {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Chemin {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        let mut noms = Vec::new();
        for n in t.split('.') {
            noms.push(NomDeCase::lire(n).ok_or_else(|| D::Error::custom(format!("la case « {} » n'existe dans aucune fiche", t)))?);
        }
        let Some(nom) = noms.pop() else { return Err(D::Error::custom("un chemin de case vide")) };
        Ok(Chemin { devant: noms, nom })
    }
}

impl<'de> Deserialize<'de> for Condition {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Lue;
        impl<'de> Visitor<'de> for Lue {
            type Value = Condition;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("une condition (un objet) ou une liste de conditions")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Condition, A::Error> {
                let mut out: Vec<(NomDeCase, Vec<String>)> = Vec::new();
                while let Some((k, v)) = m.next_entry::<NomDeCase, Vec<String>>()? {
                    if out.iter().any(|(x, _)| *x == k) {
                        return Err(A::Error::custom(format!("la clé {} est répétée", k)));
                    }
                    out.push((k, v));
                }
                Ok(Condition::Toutes(out))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Condition, A::Error> {
                let mut out = Vec::new();
                while let Some(c) = s.next_element::<Condition>()? {
                    out.push(c);
                }
                Ok(Condition::UneDe(out))
            }
        }
        d.deserialize_any(Lue)
    }
}

/// La valeur d'une case comme la page la compare (`String(v ?? "").trim()`) : vide, un mot, ou une structure.
enum VueDeLaPage {
    Vide,
    Mot(String),
    Structure,
}

fn comme_la_page(v: MotEcrit) -> VueDeLaPage {
    match v {
        MotEcrit::Vide => VueDeLaPage::Vide,
        MotEcrit::Mot(s) | MotEcrit::Nombre(s) => VueDeLaPage::Mot(s.trim().to_string()),
        MotEcrit::OuiNon(b) => VueDeLaPage::Mot(b.to_string()),
        MotEcrit::Structure | MotEcrit::StructureVide => VueDeLaPage::Structure,
    }
}

impl Condition {
    /// Les cases qu'elle nomme.
    fn noms(&self) -> Vec<NomDeCase> {
        match self {
            Condition::Toutes(l) => l.iter().map(|(k, _)| *k).collect(),
            Condition::UneDe(l) => l.iter().flat_map(Condition::noms).collect(),
        }
    }

    /// LA CONDITION REMPLIE PAR LA FICHE `donnees` : la meme regle que la page applique pour replier un champ ; un manque de
    /// « Pour demarrer » et un refus de la DSN se jugent sur ce que l'ecran montre.
    pub fn remplie(&self, donnees: &impl FicheSaisie) -> bool {
        self.remplie_par(&|k| donnees.ecrite(CaseDeFiche::Case(k)))
    }

    /// LA CONDITION REMPLIE PAR CE QU'ECRIT CHAQUE CASE QU'ELLE NOMME (`ecrite`) : celle d'une fiche (`remplie`), ou celle
    /// d'une case d'une structure, que les autres cases de sa structure ouvrent (le numero du jour du versement).
    pub fn remplie_par(&self, ecrite: &dyn Fn(NomDeCase) -> MotEcrit) -> bool {
        match self {
            Condition::UneDe(l) => l.iter().any(|c| c.remplie_par(ecrite)),
            Condition::Toutes(l) => l.iter().all(|(k, vals)| {
                let admet = |t: &str| vals.iter().any(|x| x == t);
                match comme_la_page(ecrite(*k)) {
                    VueDeLaPage::Vide => admet(""),
                    VueDeLaPage::Mot(v) => admet(&v) || (admet("*") && !v.is_empty() && v != "false"),
                    VueDeLaPage::Structure => admet("*"),
                }
            }),
        }
    }
}

/// La longueur, en caracteres, d'un texte ecrit tel qu'on l'a tape (sans les blancs autour) ; aucun texte : zero.
fn longueur_ecrite(m: &MotEcrit) -> usize {
    match m {
        MotEcrit::Mot(t) => t.trim().chars().count(),
        MotEcrit::Vide | MotEcrit::Nombre(_) | MotEcrit::OuiNon(_) | MotEcrit::Structure | MotEcrit::StructureVide => 0,
    }
}

/// Une condition absente est remplie : le champ vaut pour toute fiche.
pub fn condition_remplie(si: Option<&Condition>, donnees: &impl FicheSaisie) -> bool {
    si.is_none_or(|c| c.remplie(donnees))
}

socle::designations!(SorteDeTexte, Largeur, CaseFermee, Libelles, Condition, Avance, Chemin, ActeExigeant, CaseDeFiche, NomDeCase);

/// UNE CASE DU TIROIR « Avancé » (`avance` de `champs-base.json`) : un cas particulier, et ce qui y est le cas
/// ordinaire. Le tiroir s'ouvre de lui-meme quand une de ses cases s'en ecarte (`Champ::ecart`) ; une case sans `avance`
/// est sur le chemin simple.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Avance {
    /// Toute valeur dite s'ecarte du cas ordinaire, qui est de n'en rien dire.
    CasParticulier,
    /// Une case ordinaire rangee sous « Avancé » (ce que le metier remplit, un matricule, la date anniversaire des
    /// droits d'un intermittent) : remplie ou non, sa valeur n'est jamais un ecart.
    ToujoursRemplie,
    /// L'organisme que le code postal de la compagnie donne est le cas ordinaire (`urssaf`).
    DuCodePostal,
    /// Ces valeurs sont le cas ordinaire.
    Ordinaire(Vec<String>),
}

socle::donnee_livree! {
    /// `Champ` : une ligne de la table.
    #[derive(Debug, Clone, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Champ {
        pub cle: CaseDeFiche,
        /// LE BLOC TITRE OU LA CASE SE RANGE A L'ECRAN (`bloc`) : un des blocs que la table declare pour sa fiche (`blocs`),
        /// dans leur ordre ; `""`, un bloc sans titre.
        pub bloc: String,
        /// Sa largeur a l'ecran (`largeur`).
        pub largeur: Largeur,
        /// Elle ne s'ouvre que si une autre case est trop longue (`si_plus_long`).
        pub si_plus_long: Option<PlusLong>,
        pub libelle: String,
        /// Ce que la table dit de plus d'un texte libre (`texte`).
        pub texte: Option<SorteDeTexte>,
        /// CE QUE LA CASE DEMANDE, en une phrase courte, au survol : toute reponse la porte.
        pub aide: String,
        /// CE QU'IL Y A DE PLUS A SAVOIR (comment la remplir, la regle et son texte) : le « i » de la case, lu a la demande (la
        /// route `explication`) ; absent : l'aide dit tout.
        pub i: Option<CeQueDitLeI>,
        pub exemple: String,
        pub choix: Vec<String>,
        pub declare: bool,
        pub derive_de: Option<CaseDeFiche>,
        pub rubrique: Option<RubriqueDeLaNorme>,
        pub si: Option<Condition>,
        pub si_etablissements: bool,
        pub si_entreprise: Option<Condition>,
        /// La case est un cas particulier, rangee sous « Avancé », et ce qui y est le cas ordinaire (`avance`).
        pub avance: Option<Avance>,
        /// La case a cocher est fermee pour l'instant, et pourquoi (`fermee`).
        pub fermee: Option<CaseFermee>,
        /// Quand la compagnie DOIT le remplir (`exige_si`, meme forme que `si`) : `Champ::exige`.
        pub exige_si: Option<Condition>,
        pub ecran: bool,
        /// Les actes qui ne se font pas sans lui (`exige_par` : `dsn`, `dpae`, `contrat`, `bulletin`, `certificat`, `paie`) :
        /// LA SEULE LISTE de ce qu'un acte exige d'une fiche, que « Pour demarrer » (`demarrage::manques`) et l'acte
        /// (`refus_des_manques`) lisent.
        pub exige_par: Option<Vec<ActeExigeant>>,
        /// Les gestes qu'il sert sans les bloquer (`utile_pour`, meme vocabulaire que `exige_par`) : sans lui, ils se font
        /// autrement, ce que dit `sinon`. « Pour demarrer » le dit : « utile pour ... ; sinon, ... ».
        pub utile_pour: Option<Vec<ActeExigeant>>,
        /// Ce qui se passe sans lui, quand rien ne se refuse (`sinon`).
        pub sinon: Option<String>,
        /// Les cases d'une structure (`champs`), decrites chacune ; une autre cle s'y refuse. Une case peut etre un chemin
        /// (`taux.t1_cadre` : la case `t1_cadre` du bloc `taux`).
        pub champs: Option<Vec<Case>>,
        /// Ce que l'ecran dit de chaque valeur d'une liste de choix (`libelles`, `""` : la ligne vide).
        pub libelles: Option<Libelles>,
        /// Une structure en lignes (`ligne` : le nom d'une ligne, « établissement ») ; absente : un seul objet.
        pub ligne: Option<String>,
        /// Le commentaire du champ.
        pub note: Option<String>,
    }
    poses {
        /// LA PIECE DE LA CASE, tiree de sa forme (`crate::fiche::CaseDeFiche::piece`), jamais de la table ; `None` : tout
        /// calcul la lit. Posee a la lecture de la table (`table`).
        pub piece: Option<Piece>,
        /// CE QUE SA FORME DECLARE (`crate::fiche::FormeDeCase`) : ses cases, s'il est une structure, que la saisie lit. Posee a
        /// la lecture de la table ; `None` pour la ligne de l'histoire, qui n'est pas une case.
        pub declaree: Option<Declaree<CaseDeFiche>>,
    }
}

socle::donnee_livree! {
    /// UNE CASE D'UNE STRUCTURE (`champs` d'une ligne de la table) : ce qu'elle porte et comment l'ecran la montre. Ce qui
    /// n'a de sens que pour un champ de la fiche (ce qu'il declare, sa case a cocher, les permanents) n'y existe pas.
    #[derive(Debug, Clone, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Case {
        pub cle: Chemin,
        pub libelle: String,
        /// Ce que la table dit de plus d'un texte libre (`texte`).
        pub texte: Option<SorteDeTexte>,
        pub ecran: bool,
        pub aide: Option<String>,
        /// Son « i », comme celui d'un champ (`Champ::i`).
        pub i: Option<CeQueDitLeI>,
        pub exemple: Option<String>,
        pub derive_de: Option<Chemin>,
        pub exige_par: Option<Vec<ActeExigeant>>,
        pub choix: Option<Vec<String>>,
        pub libelles: Option<Libelles>,
        /// La case ne se montre que si la configuration le dit (`si_configuration` : un drapeau de la route `etat`).
        pub si_configuration: Option<String>,
        /// La case ne se montre que si les autres cases de sa structure le disent (`si`, la forme d'une condition : chaque
        /// case nommee, de la meme structure, vaut l'une des valeurs listees) : le numero du jour du versement, pour un jour
        /// du mois ou du mois suivant.
        pub si: Option<Condition>,
    }
    poses {
        /// CE QUE SA FORME DECLARE (`crate::fiche::FormeDeCase`, la case de la structure au bout de son chemin) : sa sorte.
        /// Posee a la lecture de la table (`ranger`).
        pub declaree: Option<Declaree>,
    }
}

/// Ce qu'un champ et une case d'une structure ont en commun : leur nom, et la case dont ils se deduisent.
trait Ligne {
    type Nom: PartialEq;
    fn cle(&self) -> &Self::Nom;
    fn derive_de(&self) -> Option<&Self::Nom>;
    /// La case se deduit d'une forme lisible.
    fn calcule(&self) -> bool {
        self.derive_de().is_some()
    }
}

impl Ligne for Champ {
    type Nom = CaseDeFiche;
    fn cle(&self) -> &CaseDeFiche {
        &self.cle
    }
    fn derive_de(&self) -> Option<&CaseDeFiche> {
        self.derive_de.as_ref()
    }
}

impl Ligne for Case {
    type Nom = Chemin;
    fn cle(&self) -> &Chemin {
        &self.cle
    }
    fn derive_de(&self) -> Option<&Chemin> {
        self.derive_de.as_ref()
    }
}

/// La case que l'ecran montre pour `c` : celle dont il se deduit, s'il se deduit.
fn montre<'a, L: Ligne>(liste: &'a [L], c: &'a L) -> &'a L {
    match c.derive_de().and_then(|d| liste.iter().find(|x| x.cle() == d)) {
        Some(source) => source,
        None => c,
    }
}

impl Champ {
    /// `Champ.calcule` : le champ se deduit d'une forme lisible.
    pub fn calcule(&self) -> bool {
        Ligne::calcule(self)
    }

    /// SA SORTE (`sorte_de`) : celle du type de sa case, ou ce que sa ligne dit de plus d'un texte libre ; aucune pour la
    /// ligne de l'histoire.
    pub fn sorte(&self) -> Option<SorteDeCase> {
        sorte_de(self.declaree.as_ref().map(|d| d.sorte), self.texte)
    }

    /// La case que l'ecran montre pour lui : la forme lisible dont il se deduit, ou lui-meme.
    pub fn a_l_ecran(&self) -> CaseDeFiche {
        match self.derive_de {
            Some(source) => source,
            None => self.cle,
        }
    }

    /// Le champ s'applique-t-il a la fiche `donnees` : sa condition `si`, et `exige_si` quand il en a une.
    fn applicable(&self, donnees: &impl FicheSaisie) -> bool {
        condition_remplie(self.si.as_ref(), donnees) && (self.exige_si.is_none() || self.exige(donnees))
    }

    /// Le champ de la fiche `donnees` est-il A L'ECRAN ? Il se saisit (ni deduit, ni hors de l'ecran), sa condition `si`
    /// est remplie par la fiche, celle de l'entreprise (`si_entreprise`, pour la fiche d'un salarie ou d'un spectacle :
    /// `entreprise`) aussi, sa piece est ouverte pour elle (`ouverte(piece, cle)` : la fiche peut avoir un calcul qui la
    /// lit, `routes::fiches::montres`) et la compagnie a plusieurs etablissements s'il les nomme (`si_etablissements`).
    /// La page montre ce que cette fonction dit (`routes::fiches::montres`), et rien d'autre.
    pub fn montre(&self, donnees: &impl FicheSaisie, entreprise: Option<&ChampsEntreprise>, ouverte: impl Fn(Piece, CaseDeFiche) -> bool, etablissements: bool) -> bool {
        self.ecran
            && !self.calcule()
            && condition_remplie(self.si.as_ref(), donnees)
            && entreprise.is_none_or(|e| condition_remplie(self.si_entreprise.as_ref(), e))
            && self.piece.is_none_or(|p| ouverte(p, self.cle))
            && !(self.si_etablissements && !etablissements)
            && self.si_plus_long.as_ref().is_none_or(|p| donnees.dite(self.cle) || longueur_ecrite(&donnees.ecrite(p.case)) > p.longueur.0)
    }

    /// La case du tiroir « Avancé » s'ecarte-t-elle du cas ordinaire dans la fiche `donnees` (`Avance`) ? `du_code_postal` :
    /// l'organisme Urssaf que le code postal de la compagnie donne. Vide ou « non » n'est jamais un ecart.
    pub fn ecart(&self, donnees: &impl FicheSaisie, du_code_postal: Option<&str>) -> bool {
        // Une case hors du tiroir n'a pas de cas ordinaire dont s'ecarter.
        self.avance.as_ref().is_some_and(|a| self.ecart_de(a, donnees, du_code_postal))
    }

    fn ecart_de(&self, a: &Avance, donnees: &impl FicheSaisie, du_code_postal: Option<&str>) -> bool {
        let mot = match comme_la_page(donnees.ecrite(self.cle)) {
            VueDeLaPage::Vide => return false,
            VueDeLaPage::Structure => return donnees.dite(self.cle) && !matches!(a, Avance::ToujoursRemplie),
            VueDeLaPage::Mot(m) if m.is_empty() || m == "false" => return false,
            VueDeLaPage::Mot(m) => m,
        };
        match a {
            Avance::CasParticulier => true,
            Avance::ToujoursRemplie => false,
            Avance::DuCodePostal => Some(mot.as_str()) != du_code_postal,
            Avance::Ordinaire(valeurs) => !valeurs.iter().any(|v| v.eq_ignore_ascii_case(&mot)),
        }
    }

    /// Le champ est-il EXIGE de la compagnie `donnees` ? Sa condition `exige_si` de `champs-base.json`, la seule : la
    /// fiche (« Pour demarrer », `demarrage::manques`) et la declaration qui le lit (la DSN, pour la licence) la lisent
    /// toutes deux. Un champ sans `exige_si` n'est exige de personne par cette voie. Un champ exige est toujours montre
    /// (`tests/routes/demarrage.rs` le verifie sur toutes les conventions).
    pub fn exige(&self, donnees: &impl FicheSaisie) -> bool {
        self.exige_si.as_ref().is_some_and(|e| e.remplie(donnees)) && condition_remplie(self.si.as_ref(), donnees)
    }

    /// Une ligne de `description` : ce que l'interface consomme.
    fn description(&self) -> Description<'_> {
        Description {
            cle: self.cle,
            libelle: &self.libelle,
            forme: self.sorte(),
            aide: &self.aide,
            exemple: &self.exemple,
            choix: &self.choix,
            declare: self.declare,
            forme_libelle: match self.champs {
                Some(_) => Some("sous-objet : ses cases sont dans `champs`, une autre clé se refuse"),
                None => self.sorte().map(SorteDeCase::libelle),
            },
            calcule: self.calcule(),
            derive_de: self.derive_de,
            rubrique: self.rubrique,
            piece: self.piece,
            si: self.si.as_ref(),
            si_etablissements: self.si_etablissements,
            si_entreprise: self.si_entreprise.as_ref(),
            avance: self.avance.as_ref(),
            exige_si: self.exige_si.as_ref(),
            ecran: self.ecran,
            exige_par: self.exige_par.as_deref(),
            bloque: self.exige_par.as_deref().and_then(actes_en_clair),
            utile_pour: self.utile_pour.as_deref(),
            utile: self.utile_pour.as_deref().and_then(actes_en_clair),
            sinon: self.sinon.as_deref(),
            champs: self.champs.as_ref().map(|l| l.iter().map(Case::description).collect()),
            libelles: self.libelles.as_ref(),
            ligne: self.ligne.as_deref(),
            // Le bouton qui ajoute une ligne a une liste de cases (un etablissement).
            ajouter_dit: self.ligne.as_ref().map(|l| format!("+ Ajouter un {}", l)),
        }
    }
}

impl Case {
    /// La case se deduit d'une forme lisible.
    pub fn calcule(&self) -> bool {
        Ligne::calcule(self)
    }

    /// SA SORTE (`sorte_de`) : celle du type de la case de sa structure, ou ce que sa ligne dit de plus d'un texte libre.
    pub fn sorte(&self) -> Option<SorteDeCase> {
        sorte_de(self.declaree.as_ref().map(|d| d.sorte), self.texte)
    }

    fn description(&self) -> DescriptionDeCase<'_> {
        DescriptionDeCase {
            cle: &self.cle,
            libelle: &self.libelle,
            forme: self.sorte(),
            forme_libelle: self.sorte().map(SorteDeCase::libelle),
            calcule: self.calcule(),
            derive_de: self.derive_de.as_ref(),
            ecran: self.ecran,
            aide: self.aide.as_deref(),
            exemple: self.exemple.as_deref(),
            choix: self.choix.as_deref(),
            exige_par: self.exige_par.as_deref(),
            bloque: self.exige_par.as_deref().and_then(actes_en_clair),
            libelles: self.libelles.as_ref(),
            si_configuration: self.si_configuration.as_deref(),
            si: self.si.as_ref(),
        }
    }
}

/// LA DESCRIPTION D'UN CHAMP, telle que la page la lit (`fiche.js`) : sa ligne de la table, et ce qui s'en deduit (le
/// libelle de sa forme, s'il se calcule, ce qu'il bloque ou sert, en clair).
#[derive(Debug, Clone, Serialize)]
pub struct Description<'a> {
    pub cle: CaseDeFiche,
    pub libelle: &'a str,
    /// Sa sorte (`Champ::sorte`) ; aucune pour la ligne de l'histoire.
    pub forme: Option<SorteDeCase>,
    pub aide: &'a str,
    pub exemple: &'a str,
    pub choix: &'a [String],
    pub declare: bool,
    pub forme_libelle: Option<&'static str>,
    pub calcule: bool,
    /// La rubrique part a l'ecran : un compte rendu d'organisme parle de « S21.G00.30.010 en anomalie », pas de
    /// « commune ».
    pub derive_de: Option<CaseDeFiche>,
    pub rubrique: Option<RubriqueDeLaNorme>,
    /// La piece de la case (`Champ::piece`) : elle reste dans la description, l'ecran replie le bloc dont aucune case
    /// n'est montree (`montres`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piece: Option<Piece>,
    pub si: Option<&'a Condition>,
    pub si_etablissements: bool,
    pub si_entreprise: Option<&'a Condition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avance: Option<&'a Avance>,
    pub exige_si: Option<&'a Condition>,
    pub ecran: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exige_par: Option<&'a [ActeExigeant]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bloque: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utile_pour: Option<&'a [ActeExigeant]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sinon: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub champs: Option<Vec<DescriptionDeCase<'a>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelles: Option<&'a Libelles>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ligne: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ajouter_dit: Option<String>,
}

/// La description d'une case d'une structure (`champs` d'une `Description`).
#[derive(Debug, Clone, Serialize)]
pub struct DescriptionDeCase<'a> {
    pub cle: &'a Chemin,
    pub libelle: &'a str,
    pub forme: Option<SorteDeCase>,
    pub forme_libelle: Option<&'static str>,
    pub calcule: bool,
    pub derive_de: Option<&'a Chemin>,
    pub ecran: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aide: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exemple: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choix: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exige_par: Option<&'a [ActeExigeant]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bloque: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelles: Option<&'a Libelles>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub si_configuration: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub si: Option<&'a Condition>,
}

socle::noms_fermes! {
    /// LES CATEGORIES DE LA FICHE EMPLOYEUR (Leandre, 23/12/2026 : « rendre la page de config plus lisible avec des
    /// catégories plus claires ») : la fiche est une, la page en montre une categorie a la fois, et le menu les nomme sous
    /// « Employeur ».
    CategorieDeLEmployeur, "une catégorie de la fiche Employeur" {
        LaCompagnie = "La compagnie",
        ConventionEtSalaries = "Convention et salariés",
        OrganismesEtCotisations = "Organismes et cotisations",
        SignataireEtCourriels = "Signataire et courriels",
    }
}

socle::donnee_livree! {
    /// UNE CATEGORIE ET SES BLOCS, dans l'ordre ou l'ecran les montre.
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct BlocsDUneCategorie {
        pub categorie: CategorieDeLEmployeur,
        pub blocs: Vec<String>,
    }
}

socle::donnee_livree! {
    /// LES BLOCS TITRES DE CHAQUE FICHE, dans l'ordre ou l'ecran les montre (`blocs` de la table), ceux de l'employeur ranges
    /// par categorie ; chaque case en nomme un.
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Blocs {
        entreprise: Vec<BlocsDUneCategorie>,
        salarie: Vec<String>,
        spectacle: Vec<String>,
    }
}

socle::donnee_livree! {
    /// La table des trois fiches.
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Table {
        blocs: Blocs,
        entreprise: Vec<Champ>,
        salarie: Vec<Champ>,
        spectacle: Vec<Champ>,
    }
}

/// LES CHEMINS DES CASES QU'UNE STRUCTURE DECLARE (`crate::fiche::Declaree`) : chaque case, ou celles de son bloc.
fn feuilles<'a>(declarees: &'a [Declaree], devant: &[NomDeCase], out: &mut Vec<(Chemin, &'a Declaree)>) {
    for d in declarees {
        if d.cases.is_empty() {
            out.push((Chemin { devant: devant.to_vec(), nom: d.cle }, d));
        } else {
            let plus: Vec<NomDeCase> = devant.iter().copied().chain(std::iter::once(d.cle)).collect();
            feuilles(&d.cases, &plus, out);
        }
    }
}

/// LA TABLE LUE CONTRE LA FORME DES FICHES (`crate::fiche`) : chaque ligne d'une fiche est une case que sa forme declare,
/// chaque case qu'elle declare a sa ligne (la ligne de l'histoire en plus, qui n'est pas une case), et de meme les cases
/// d'une structure que la ligne decrit (`champs`) ; sinon la table ne se lit pas. CHAQUE CASE DANS SA PIECE : celle que sa
/// forme lui donne, et nulle autre : la table n'a pas de mot pour la dire (`deny_unknown_fields`).
fn ranger(mut t: Table) -> R<Table> {
    let de_l_employeur: Vec<String> = t.blocs.entreprise.iter().flat_map(|c| c.blocs.iter().cloned()).collect();
    let fiches: [(NomDeFiche, &mut Vec<Champ>, Vec<Declaree<CaseDeFiche>>, &[String]); 3] = [
        (NomDeFiche::Entreprise, &mut t.entreprise, crate::fiche::ChampsEntreprise::cases(), &de_l_employeur),
        (NomDeFiche::Salarie, &mut t.salarie, crate::fiche::ChampsSalarie::cases(), &t.blocs.salarie),
        (NomDeFiche::Spectacle, &mut t.spectacle, crate::fiche::ChampsSpectacle::cases(), &t.blocs.spectacle),
    ];
    let faute = |ou: String| socle::echec::livree(&BASE, &ou);
    for (nom, champs, declarees, blocs) in fiches {
        // CHAQUE CASE DANS UN BLOC DECLARE, et la table rangee bloc par bloc, dans l'ordre des blocs : dans un bloc, l'ordre
        // de la table. L'ecran et la route `fiche` lisent cet ordre-la.
        if let Some(c) = champs.iter().find(|c| !blocs.contains(&c.bloc)) {
            return Err(faute(format!("{}.{} : le bloc « {} » n'est pas un bloc de la fiche", nom, c.cle, c.bloc)));
        }
        champs.sort_by_key(|c| blocs.iter().position(|b| *b == c.bloc));
        // CE QUE LA TABLE DIT D'UN TEXTE LIBRE (`texte`) ne se dit que d'une case dont le type dit un texte : la sorte de
        // toute autre est celle de son type, et la table ne la redit pas.
        let texte_hors_d_un_texte = |sorte: Option<SorteDeCase>, texte: Option<SorteDeTexte>| texte.is_some() && sorte != Some(SorteDeCase::Texte);
        if let Some(c) = champs.iter().find(|c| c.cle == CaseDeFiche::Case(NomDeCase::HISTORIQUE) && c.texte.is_some()) {
            return Err(faute(format!("{}.{} : la ligne de l'histoire n'est pas une case, elle n'a pas de texte", nom, c.cle)));
        }
        // UNE AIDE NE NOMME AUCUN TEXTE, et une grandeur que disent le nom d'une case ou son aide est dans les textes de son « i ».
        let des_champs = champs.iter().map(|c| (c.cle.to_string(), &c.libelle, Some(&c.aide), &c.i));
        let des_structures = champs.iter().flat_map(|c| c.champs.iter().flatten().map(move |s| (format!("{}.{}", c.cle, s.cle), &s.libelle, s.aide.as_ref(), &s.i)));
        for (cle, libelle, aide, i) in des_champs.chain(des_structures) {
            let textes: Vec<&str> = i.iter().filter_map(|i| i.selon()).flat_map(|s| s.citations()).collect();
            for phrase in std::iter::once(libelle).chain(aide) {
                if let Some(n) = socle::valeur_de_texte::grandeur_non_dite(phrase, &textes) {
                    return Err(faute(format!("{}.{} : aucun texte de son « i » ne dit « {} »", nom, cle, n)));
                }
            }
            let Some(aide) = aide else { continue };
            crate::avis::aide_sans_texte(aide).map_err(|m| faute(format!("{}.{} : {}", nom, cle, m)))?;
        }
        for c in champs.iter_mut().filter(|c| c.cle != CaseDeFiche::Case(NomDeCase::HISTORIQUE)) {
            let Some(d) = declarees.iter().find(|d| d.cle == c.cle) else {
                return Err(faute(format!("{}.{} : la fiche {} ne déclare pas cette case", nom, c.cle, nom)));
            };
            if texte_hors_d_un_texte(Some(d.sorte), c.texte) {
                return Err(faute(format!("{}.{} : son type dit sa sorte ({:?}), la table n'en dit pas le texte", nom, c.cle, d.sorte)));
            }
            if let Some(cases) = c.champs.as_mut().filter(|l| !l.is_empty()) {
                let mut declares = Vec::new();
                feuilles(&d.cases, &[], &mut declares);
                for s in cases.iter_mut() {
                    let Some((_, ds)) = declares.iter().find(|(x, _)| *x == s.cle) else {
                        return Err(faute(format!("{}.{}.{} : la structure ne déclare pas cette case", nom, c.cle, s.cle)));
                    };
                    if texte_hors_d_un_texte(Some(ds.sorte), s.texte) {
                        return Err(faute(format!("{}.{}.{} : son type dit sa sorte ({:?}), la table n'en dit pas le texte", nom, c.cle, s.cle, ds.sorte)));
                    }
                    s.declaree = Some((*ds).clone());
                }
                if let Some((x, _)) = declares.iter().find(|(x, _)| !cases.iter().any(|s| s.cle == *x)) {
                    return Err(faute(format!("{}.{}.{} : une case de la structure sans sa ligne", nom, c.cle, x)));
                }
                // La condition d'une case (`si`) ne nomme que des cases de sa structure.
                for s in cases.iter() {
                    if let Some(n) = s.si.iter().flat_map(Condition::noms).find(|n| !declares.iter().any(|(x, _)| *x == Chemin::de(*n))) {
                        return Err(faute(format!("{}.{}.{} : sa condition nomme {}, hors de la structure", nom, c.cle, s.cle, n)));
                    }
                }
            }
            // UNE CASE FERMEE EST UNE CASE A COCHER (`CaseFermee`) : son refus et son dessin ne savent fermer qu'un oui-non.
            if c.fermee.is_some() && d.sorte != SorteDeCase::OuiNon {
                return Err(faute(format!("{}.{} : seule une case à cocher se ferme (fermee)", nom, c.cle)));
            }
            c.piece = c.cle.piece();
            c.declaree = Some(d.clone());
        }
        if let Some(d) = declarees.iter().find(|d| !champs.iter().any(|c| c.cle == d.cle)) {
            return Err(faute(format!("{}.{} : une case de la fiche sans sa ligne", nom, d.cle)));
        }
    }
    // LE SERVICE DE SANTE AU TRAVAIL SE CHOISIT PAR SON NOM, dans le referentiel de l'Urssaf (`spst::BaseSpst::choix`) :
    // la description de la case dit ses choix et ce que la page en montre.
    let medecine: CaseDeFiche = crate::fiche::CaseEntreprise::MedecineTravail.into();
    let c = t.entreprise.iter_mut().find(|c| c.cle == medecine).ok_or_else(|| faute(format!("entreprise.{} : sa ligne manque", medecine)))?;
    let choix = crate::spst::base()?.choix()?;
    c.choix = choix.iter().map(|(code, _)| code.clone()).collect();
    c.libelles = Some(Libelles(choix));
    Ok(t)
}

/// La table livree des cases des fiches, sous `donnees/`.
pub const BASE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("champs-base.json");

/// La table des cases des fiches, rangée dans le programme, rangée contre la forme des fiches (`ranger`) une fois par
/// processus. Elle se prête pour toute la vie du programme : les descriptions des cases la citent (`Description`).
pub fn table() -> R<&'static Table> {
    static TABLE: OnceLock<Arc<Table>> = OnceLock::new();
    if let Some(t) = TABLE.get() {
        return Ok(t);
    }
    socle::forme::livree(&TABLE, include_str!("../../../../logiciel/donnees/champs-base.json"), socle::du_logiciel!("La table des cases des fiches, livrée, ne se lit pas."), ranger)?;
    table()
}

impl Table {
    /// Les champs de la fiche `nom` (`entreprise`, `salarie`, `spectacle`), tels que la table livree les decrit.
    pub fn de(&self, nom: NomDeFiche) -> &[Champ] {
        match nom {
            NomDeFiche::Entreprise => &self.entreprise,
            NomDeFiche::Salarie => &self.salarie,
            NomDeFiche::Spectacle => &self.spectacle,
        }
    }
}

/// Les categories de la fiche Employeur, dans l'ordre du menu, chacune ses blocs.
pub fn categories_de_l_employeur() -> R<&'static [BlocsDUneCategorie]> {
    Ok(&table()?.blocs.entreprise)
}

/// Les champs d'une fiche (`entreprise`, `salarie`, `spectacle`).
pub fn fiche(nom: NomDeFiche) -> R<Vec<Champ>> {
    Ok(table()?.de(nom).to_vec())
}

/// LES FORMES LISIBLES DES STRUCTURES DE LA FICHE `nom` : les cases d'ou une autre case de leur structure se deduit
/// (`derive_de`). L'ecran les comble ; elles ne se declarent pas.
pub fn formes_lisibles(nom: NomDeFiche) -> R<Vec<CaseDeFiche>> {
    Ok(table()?.de(nom).iter().flat_map(|c| c.champs.iter().flatten()).filter_map(|c| c.derive_de.as_ref().map(|d| d.nom.into())).collect())
}

/// LES CASES DES STRUCTURES DE LA FICHE `nom` OU UN OUI-NON SE CHOISIT (`choix` : `true`, `false` ; le conjoint couvert par
/// la complementaire sante) : ni l'un ni l'autre n'est choisi, la case est vide ; « Non » est une reponse. Une case a
/// cocher, elle, n'a que deux etats.
pub fn oui_non_a_dire(nom: NomDeFiche) -> R<Vec<CaseDeFiche>> {
    let oui_non = |c: &Case| c.choix.as_deref().is_some_and(|l| l.iter().any(|v| v == "false"));
    Ok(table()?.de(nom).iter().flat_map(|c| c.champs.iter().flatten()).filter(|c| oui_non(c)).map(|c| c.cle.nom.into()).collect())
}

/// Le champ `cle` de la fiche `nom`, s'il existe.
pub fn champ(nom: NomDeFiche, cle: impl Into<CaseDeFiche>) -> R<Option<Champ>> {
    let cle = cle.into();
    Ok(table()?.de(nom).iter().find(|c| c.cle == cle).cloned())
}

/// `description(nom_fiche)` : chaque champ, tel que l'interface le lit.
pub fn description(nom: NomDeFiche) -> R<Vec<Description<'static>>> {
    Ok(table()?.de(nom).iter().map(Champ::description).collect())
}

// ------------------------------------------------------------------ ce qui manque

/// UN ACTE QU'UNE CASE DE FICHE EXIGE OU SERT : ce que `champs-base.json` nomme dans `exige_par` (l'acte ne se fait pas
/// sans la case) et `utile_pour` (le geste se fait autrement sans elle). Une liste du logiciel, ses actes : la DSN, la
/// DPAE, le contrat, le bulletin, le certificat Congés Spectacles, toute paie, la paie d'un intermittent, l'envoi par
/// courriel. Ecrit par son mot (`dsn`, `dpae`, `contrat`, `bulletin`, `certificat`, `paie`, `paie_intermittent`,
/// `envoi`) ; un autre mot refuse la table a sa lecture. Ce n'est pas la sorte d'un envoi au journal (`documents::Acte`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActeExigeant {
    Dsn,
    Dpae,
    Contrat,
    Bulletin,
    Certificat,
    Paie,
    PaieIntermittent,
    Envoi,
}

impl ActeExigeant {
    pub const TOUS: [ActeExigeant; 8] = [
        ActeExigeant::Dsn,
        ActeExigeant::Dpae,
        ActeExigeant::Contrat,
        ActeExigeant::Bulletin,
        ActeExigeant::Certificat,
        ActeExigeant::Paie,
        ActeExigeant::PaieIntermittent,
        ActeExigeant::Envoi,
    ];

    /// Son mot, tel que `champs-base.json` l'ecrit.
    pub fn texte(self) -> &'static str {
        match self {
            ActeExigeant::Dsn => "dsn",
            ActeExigeant::Dpae => "dpae",
            ActeExigeant::Contrat => "contrat",
            ActeExigeant::Bulletin => "bulletin",
            ActeExigeant::Certificat => "certificat",
            ActeExigeant::Paie => "paie",
            ActeExigeant::PaieIntermittent => "paie_intermittent",
            ActeExigeant::Envoi => "envoi",
        }
    }

    /// Son nom en clair.
    pub fn en_clair(self) -> &'static str {
        match self {
            ActeExigeant::Dsn => "la DSN",
            ActeExigeant::Dpae => "la DPAE",
            ActeExigeant::Contrat => "les contrats",
            ActeExigeant::Bulletin => "les bulletins",
            ActeExigeant::Certificat => "les certificats Congés Spectacles",
            ActeExigeant::Paie => "toute paie",
            ActeExigeant::PaieIntermittent => "la paie d'un intermittent",
            ActeExigeant::Envoi => "l'envoi par courriel de ses contrats et de ses documents",
        }
    }
}

impl std::fmt::Display for ActeExigeant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.texte())
    }
}

impl<'de> Deserialize<'de> for ActeExigeant {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mot = String::deserialize(d)?;
        match ActeExigeant::TOUS.into_iter().find(|a| a.texte() == mot) {
            Some(a) => Ok(a),
            None => Err(serde::de::Error::custom(format!(
                "Acte inconnu : {}. Les actes sont {}.",
                socle::fichiers::repr(&mot),
                ActeExigeant::TOUS.map(ActeExigeant::texte).join(", ")
            ))),
        }
    }
}

/// « la DSN, la DPAE et les contrats » ; aucun acte, rien a dire.
pub fn actes_en_clair(actes: &[ActeExigeant]) -> Option<String> {
    let noms: Vec<&str> = actes.iter().map(|a| a.en_clair()).collect();
    let (dernier, debut) = noms.split_last()?;
    Some(match debut {
        [] => dernier.to_string(),
        _ => format!("{} et {}", debut.join(", "), dernier),
    })
}

/// CE QU'UNE CASE SERT : les actes qui ne se font pas sans elle (`exige_par`), ou les gestes qu'elle sert sans les
/// bloquer (`utile_pour`) et ce qui se passe sans elle (`sinon`).
#[derive(Debug, Clone, PartialEq)]
pub enum Sert {
    Exigee(Vec<ActeExigeant>),
    Utile { gestes: Vec<ActeExigeant>, sinon: Option<String> },
}

/// Une case vide d'une fiche qu'un acte exige ou qu'un geste sert (`Sert`).
#[derive(Debug, Clone)]
pub struct Manquant {
    /// Son chemin dans la fiche (`signataire.fonction`).
    pub cle: CheminDeFiche,
    /// La case que l'ecran montre (la forme lisible d'un champ declare : `derive_de`).
    pub ecran: CheminDeFiche,
    /// « Qui signe (fonction) ».
    pub libelle: String,
    pub aide: String,
    pub sert: Sert,
    /// Les cases d'une structure, dites (`cases_dites`).
    pub cases: Option<String>,
}

/// Ce que sert une ligne qui porte `exige_par` ou `utile_pour` ; aucune : elle ne manque a personne.
fn ce_qu_elle_sert(exige_par: Option<&Vec<ActeExigeant>>, utile_pour: Option<&Vec<ActeExigeant>>, sinon: Option<&String>) -> Option<Sert> {
    match (exige_par, utile_pour) {
        (Some(a), _) => Some(Sert::Exigee(a.clone())),
        (None, Some(u)) => Some(Sert::Utile { gestes: u.clone(), sinon: sinon.cloned() }),
        (None, None) => None,
    }
}

/// CE QUI MANQUE A LA FICHE `donnees` (`entreprise`, `salarie`) pour les actes de la compagnie : chaque champ, et chaque
/// case de structure, qui porte `exige_par` ou `utile_pour`, s'il s'applique (`si`, `exige_si` ; une case suit sa
/// structure) et qu'il est vide. Un champ declare se dit par sa forme lisible (`derive_de`).
pub fn manquants<F: FicheSaisie>(donnees: &F) -> R<Vec<Manquant>> {
    let t = table()?;
    let tous = t.de(F::NOM);
    let mut out = Vec::new();
    for c in tous.iter().filter(|c| c.applicable(donnees)) {
        let m = montre(tous, c);
        if let Some(sert) = ce_qu_elle_sert(c.exige_par.as_ref(), c.utile_pour.as_ref(), c.sinon.as_ref()) {
            if !donnees.dite(c.cle) {
                let cases = match c.champs.as_deref() {
                    Some(cs) => Some(cases_dites(cs)?).filter(|t| !t.is_empty()),
                    None => None,
                };
                out.push(Manquant {
                    cle: CheminDeFiche::de(c.cle),
                    ecran: CheminDeFiche::de(m.cle),
                    libelle: m.libelle.clone(),
                    aide: m.aide.clone(),
                    sert,
                    cases,
                });
            }
        }
        let Some(cases) = c.champs.as_deref() else { continue };
        for s in cases {
            let Some(sert) = ce_qu_elle_sert(s.exige_par.as_ref(), None, None) else { continue };
            if let Some(si) = s.si.as_ref() {
                if !si.remplie_par(&|k| donnees.ecrite_au_chemin(c.cle, &[k.nom()])) {
                    continue;
                }
            }
            let chemin: Vec<&str> = s.cle.noms().map(NomDeCase::nom).collect();
            if dit(&donnees.ecrite_au_chemin(c.cle, &chemin)) {
                continue;
            }
            let ms = montre(cases, s);
            let aide = match ms.aide.as_deref().filter(|a| !a.is_empty()) {
                Some(a) => a.to_string(),
                None => c.aide.clone(),
            };
            out.push(Manquant {
                cle: CheminDeFiche { champ: c.cle, dans: Some(s.cle.clone()) },
                ecran: CheminDeFiche { champ: c.cle, dans: Some(ms.cle.clone()) },
                libelle: format!("{} ({})", c.libelle, en_minuscule(&ms.libelle)),
                aide,
                sert,
                cases: None,
            });
        }
    }
    Ok(out)
}

/// LES CASES `cases` QUI MANQUENT A LA FICHE DU SALARIE `fiche` : sa condition remplie par la fiche (`si`, `exige_si`)
/// et par celle de l'entreprise (`si_entreprise`), et vide. Les cases sont celles que les questions de « Remplir ma
/// fiche » remplissent (`documents::fiche_questionnaire::Question`, le seul endroit qui dit qu'une case se demande au
/// salarie).
pub fn a_demander_au_salarie(fiche: &ChampsSalarie, entreprise: &ChampsEntreprise, cases: &[CaseDeFiche]) -> R<Vec<CaseDeFiche>> {
    Ok(table()?.de(NomDeFiche::Salarie)
        .iter()
        .filter(|c| cases.contains(&c.cle) && c.applicable(fiche) && condition_remplie(c.si_entreprise.as_ref(), entreprise) && !fiche.dite(c.cle))
        .map(|c| c.cle)
        .collect())
}

/// UNE FICHE QUE LA TABLE JUGE, l'une des trois, typee : ce qui lui manque (`manquants`), ses anomalies
/// (`verifier_fiche`), ce qu'un acte lui refuse (`refus_des_manques`).
#[derive(Debug, Clone, Copy)]
pub enum FicheAJuger<'a> {
    Entreprise(&'a ChampsEntreprise),
    Salarie(&'a ChampsSalarie),
    Spectacle(&'a ChampsSpectacle),
}

impl FicheAJuger<'_> {
    /// Son nom.
    pub fn nom(self) -> NomDeFiche {
        match self {
            FicheAJuger::Entreprise(_) => NomDeFiche::Entreprise,
            FicheAJuger::Salarie(_) => NomDeFiche::Salarie,
            FicheAJuger::Spectacle(_) => NomDeFiche::Spectacle,
        }
    }

    /// Le champ `c` est-il a l'ecran pour elle (`Champ::montre`) ?
    pub fn montre(self, c: &Champ, entreprise: Option<&ChampsEntreprise>, ouverte: impl Fn(Piece, CaseDeFiche) -> bool, etablissements: bool) -> bool {
        match self {
            FicheAJuger::Entreprise(f) => c.montre(f, entreprise, ouverte, etablissements),
            FicheAJuger::Salarie(f) => c.montre(f, entreprise, ouverte, etablissements),
            FicheAJuger::Spectacle(f) => c.montre(f, entreprise, ouverte, etablissements),
        }
    }

    /// Ce qui lui manque (`manquants`).
    pub fn manquants(self) -> R<Vec<Manquant>> {
        match self {
            FicheAJuger::Entreprise(f) => manquants(f),
            FicheAJuger::Salarie(f) => manquants(f),
            FicheAJuger::Spectacle(f) => manquants(f),
        }
    }
}

/// LE REFUS D'UN ACTE quand une fiche qu'il lit n'a pas ce qu'il exige (`exige_par`) : tout ce qui manque, d'un coup,
/// fiche par fiche. `fiches` : (la fiche, ou elle se remplit) ; `sauf` : les cases qu'un fait de l'acte ne demande
/// pas. `None` : rien ne manque. La phrase dit les cases, a qui ; le refus porte a part la premiere a remplir
/// et les autres (`CaseARemplir`), ou la route mene. Le refus a sa classe (`Classe::CaseExigee`) : c'est lui, et lui seul parmi les
/// refus d'une case de fiche, qui dit aussi ce que la configuration doit encore (`routes`, `demarrage::a_la_suite`).
#[track_caller]
pub fn refus_des_manques(acte: ActeExigeant, fiches: &[(FicheAJuger<'_>, crate::fiche::OuRemplir)], sauf: &[CaseDeFiche]) -> R<Option<Echec>> {
    let Some((premiere, manque)) = manques_dits(acte, fiches, sauf)? else { return Ok(None) };
    Ok(Some(premiere.refus(socle::echec::Classe::CaseExigee, socle::mots!("Pour {}, il manque {}. Rien n'est écrit.", acte.en_clair(), manque))))
}

/// CE QUI MANQUE AUX FICHES `fiches` POUR L'ACTE `acte` (`refus_des_manques`) : la premiere case a remplir, qui porte les autres, et ce qui
/// manque, a qui (« à VIDE Luc « Date de naissance » ») ; `None` : rien. Ce que dit aussi un acte qui part pour les
/// autres (la DPAE du mois, sans l'embauche d'un salarie dont la fiche n'a pas ce qu'elle exige).
pub fn manques_dits(acte: ActeExigeant, fiches: &[(FicheAJuger<'_>, crate::fiche::OuRemplir)], sauf: &[CaseDeFiche]) -> R<Option<(crate::fiche::CaseARemplir, String)>> {
    use crate::fiche::OuRemplir;
    let mut lignes = Vec::new();
    let mut a_remplir: Vec<crate::fiche::CaseARemplir> = Vec::new();
    for (fiche, ou) in fiches {
        let manquent: Vec<Manquant> = fiche.manquants()?
            .into_iter()
            .filter(|m| matches!(&m.sert, Sert::Exigee(actes) if actes.contains(&acte)) && !m.cle.seul().is_some_and(|c| sauf.contains(&c)))
            .collect();
        if manquent.is_empty() {
            continue;
        }
        a_remplir.extend(manquent.iter().map(|m| crate::fiche::CaseARemplir { ou: ou.clone(), case: Some(m.ecran.champ), dans: m.ecran.dans.as_ref().and_then(Chemin::seul), autres: Vec::new() }));
        let a_qui = match ou {
            OuRemplir::Salarie { nom, .. } => format!("à {}", nom),
            OuRemplir::Spectacle { nom, .. } => format!("au spectacle {}", nom),
            OuRemplir::Entreprise => "à l'employeur".to_string(),
            OuRemplir::Page(_) => format!("dans {}", ou.endroit()),
        };
        let cases: Vec<String> = manquent.iter().map(|m| format!("« {} »", m.libelle)).collect();
        lignes.push(format!("{} {}", a_qui, cases.join(", ")));
    }
    let mut a_remplir = a_remplir.into_iter();
    Ok(a_remplir.next().map(|premiere| (crate::fiche::CaseARemplir { autres: a_remplir.collect(), ..premiere }, lignes.join(" ; "))))
}

/// LES CASES D'UNE STRUCTURE, DITES (`champs`) : leur nom, leur forme et leurs valeurs, d'apres la seule table qui les
/// decrit (`champs-base.json`). « tva : assujettie ou exoneree ; part_tva : nombre decimal ; ... ».
pub fn cases_dites(cases: &[Case]) -> R<String> {
    let mut dites = Vec::new();
    for s in cases.iter().filter(|s| !s.calcule()) {
        let valeurs: Vec<&str> = s.choix.iter().flatten().map(String::as_str).filter(|v| !v.is_empty()).collect();
        // Toute case d'une structure a une sorte, que `ranger` pose ; sinon la table livree est fausse.
        let sorte = s.sorte().ok_or_else(|| socle::echec::livree(&BASE, &format!("{} : la case de la structure n'a pas de sorte", s.cle)))?;
        let forme = match sorte {
            SorteDeCase::OuiNon => "true ou false".to_string(),
            _ if !valeurs.is_empty() => valeurs.join(" ou "),
            f => f.libelle().to_string(),
        };
        dites.push(format!("{} : {}", s.cle, forme));
    }
    Ok(dites.join(" ; "))
}

/// « Prénom » devient « prénom » dans une phrase ; « IBAN » reste « IBAN ».
fn en_minuscule(libelle: &str) -> String {
    let mut c = libelle.chars();
    match (c.next(), c.next()) {
        (Some(p), Some(s)) if s.is_lowercase() => p.to_lowercase().chain(libelle.chars().skip(1)).collect(),
        _ => libelle.to_string(),
    }
}

/// LA CASE `case` DE LA FICHE `nom` (et celle de sa structure, `dans`) TELLE QUE LA PAGE LA MONTRE : la forme lisible dont
/// une case declaree se deduit (`derive_de`), et son libelle. Ce que nomme et vise un refus qui manque d'elle
/// (`crate::fiche::CaseARemplir::manque`).
pub fn telle_que_montree(nom: NomDeFiche, case: CaseDeFiche, dans: Option<NomDeCase>) -> R<(CaseDeFiche, Option<NomDeCase>, String)> {
    let tous = table()?.de(nom);
    let sans_ligne = |quoi: &dyn std::fmt::Display| socle::echec::livree(&BASE, &format!("{}.{} : sa ligne manque", nom, quoi));
    let c = tous.iter().find(|c| c.cle == case).ok_or_else(|| sans_ligne(&case))?;
    let c = montre(tous, c);
    let Some(dans) = dans else { return Ok((c.cle, None, c.libelle.clone())) };
    let cases = c.champs.as_deref().ok_or_else(|| sans_ligne(&dans.nom()))?;
    let s = cases.iter().find(|s| s.cle.seul() == Some(dans)).ok_or_else(|| sans_ligne(&dans.nom()))?;
    let s = montre(cases, s);
    Ok((c.cle, s.cle.seul(), format!("{} ({})", c.libelle, en_minuscule(&s.libelle))))
}
