//! Le catalogue des rubriques : ce que le calcul lit.
//!
//! Deux fichiers : `donnees/rubriques-base.json` (le logiciel) et
//! `config/rubriques-compagnie.json` (les donnees, sous la racine de la
//! compagnie). Les rubriques de la compagnie sont des regles du calcul : datees
//! comme toute la configuration, lues a la date de la periode. Le catalogue se
//! range par libelle.

use serde::Deserialize;
use crate::autre_revenu_brut::AutreElementDeRevenuBrut;
use socle::echec::Lieu;
use socle::fichiers::repr;
use socle::echec::R;
use crate::fiche::{ChampsRubrique, Datee, FicheDatee, Piece, RubriqueDatee, VoirListe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use socle::date::{repr_texte, Jour};

/// L'UNITE D'UNE RUBRIQUE : ce que sa quantite compte, la liste fermee que le moteur sait compter (`unite` de chaque
/// rubrique de `rubriques-base.json` ; sa note : « Ici le nombre se saisit »). Une unite hors de la liste se refuse a
/// la lecture de la rubrique.
///
/// Unité d'une rubrique : ce que la quantité d'une ligne compte : cachet, heure, jour, semaine, mois, service, forfait,
/// pourcentage (`rubriques-base.json`). Que portent la rubrique, ses cases `unite`, `plafond` et `aem`, une ligne du
/// brut (`LigneBrut`, sa forme écrite), une ligne de rémunération d'un mois, une grille des minima
/// (`droit::minima::Grille::unite`, ce que sa valeur paie).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unite {
    Cachet,
    Heure,
    Jour,
    Semaine,
    Mois,
    Service,
    Forfait,
    Pourcentage,
}

impl Unite {
    /// Son nom ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            Unite::Cachet => "cachet",
            Unite::Heure => "heure",
            Unite::Jour => "jour",
            Unite::Semaine => "semaine",
            Unite::Mois => "mois",
            Unite::Service => "service",
            Unite::Forfait => "forfait",
            Unite::Pourcentage => "pourcentage",
        }
    }
}

impl std::fmt::Display for Unite {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.cle())
    }
}

impl crate::fiche::FormeDeCase for Unite {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
}

/// Les natures juridiques. Elles ne commandent pas l'assujettissement (`soumis`, `imposable` le disent, rubrique par
/// rubrique) ; d'une ligne HORS assiette, elles disent ce qu'elle est pour le montant net social
/// (`Rubrique::hors_assiette`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureDeRubrique {
    Salaire,
    Frais,
    AvantageNature,
    Indemnite,
    Prime,
    Retenue,
    Absence,
    /// UNE MENTION : une quantite que le bulletin dit, et qui ne paie rien (`engagement::ligne::Mention`) : ni taux ni
    /// montant, hors du brut, de toute cotisation, de la DSN, des Conges Spectacles et des droits, par sa forme meme (elle
    /// n'a pas de montant a exclure). Un nombre qu'un texte veut voir sur le bulletin (la `source` de sa rubrique).
    Mention,
}

impl NatureDeRubrique {
    /// Son nom ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            NatureDeRubrique::Mention => "mention",
            NatureDeRubrique::Salaire => "salaire",
            NatureDeRubrique::Frais => "frais",
            NatureDeRubrique::AvantageNature => "avantage_nature",
            NatureDeRubrique::Indemnite => "indemnite",
            NatureDeRubrique::Prime => "prime",
            NatureDeRubrique::Retenue => "retenue",
            NatureDeRubrique::Absence => "absence",
        }
    }
}

/// CE EN QUOI SE DECLARE LE TRAVAIL QU'UNE LIGNE PAIE (`Rubrique::declaree_en`) : en heures, ou en cachets
/// (« Lorsque l'activité des artistes est déclarée sous la forme de cachets », annexe X, art. 3,
/// `plafond-intermittents/unedic-annexe10-convention-20241115.txt`). Sous un minimum que la convention ne fixe pas, des
/// heures se comparent au SMIC (`engagement::minima::sous_le_smic`), un cachet au plancher des cachets de la convention
/// (`engagement::minima::plancher_des_cachets`).
///
/// Ce en quoi se déclare le travail qu'une ligne paie, en heures ou en cachets : `Rubrique::declaree_en`, de sa nature
/// et de son unité), pour dire quel plancher la compare (le SMIC ou le plus bas cachet de la convention) ; ce n'est pas
/// `droit::natures::Mesure`, ce que compte une unité d'activité de la DSN (une journée y est des jours, ici des heures,
/// que le SMIC compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclareeEn {
    Heures,
    Cachets,
}

/// CE QUE LE TRAVAIL QU'UNE LIGNE PAIE FAIT DU SPECTACLE (`travail_du_spectacle`) : le repeter, ou le jouer (un cachet
/// de representation). Le texte qui distingue la periode de repetition et la premiere representation publique est cite
/// par la case qui la dit (`premiere_representation` de `champs-base.json`) ; une rubrique le dit par sa place dans
/// `rubriques-base.json` (`repetitions`, `PaieUneRepetition` ; `representations`, `CachetDeRepresentation`, chacune avec
/// son texte).
///
/// Ce que le travail qu'une ligne paie fait du spectacle : le répéter (une rubrique de `repetitions`) ou le jouer (une
/// rubrique de `representations`) ; rien pour toute autre (`catalogue::travail_du_spectacle`, par le code de la
/// rubrique, la livraison lue une fois) ; la première représentation prévue d'un spectacle se dit pour un engagement
/// qui le répète sans le jouer, quand aucun engagement validé et actif de la compagnie ne l'a joué avant lui
/// (`engagement::premiere::se_dit_pour`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TravailDuSpectacle {
    Repetition,
    Representation,
}

impl std::fmt::Display for NatureDeRubrique {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.cle())
    }
}

impl crate::fiche::FormeDeCase for NatureDeRubrique {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
}

/// Ce qu'est une ligne hors assiette (`soumis` faux) pour le montant net social (S21.G00.58.004, type 03). Decret
/// n° 2023-1378 du 28/12/2023 : CSS R. 844-1 II (atelier/reference/sources/code-de-la-securite-sociale/
/// articles-20261010.md), C. trav. R. 3243-1, 9° bis ; FAQ du BOSS, Q 2.2, 2.11 et 2.12 (atelier/reference/sources/
/// montant-net-social/LISEZ-MOI.md, et la FAQ reproduite a cote).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorsAssiette {
    /// Un remboursement de frais professionnels dans ses limites d'exoneration : n'y entre pas (Q 2.12).
    Frais,
    /// Une somme versee a l'occasion du travail, exoneree ou non (indemnites de rupture, Q 2.2) : y entre.
    Revenu,
    /// Un mouvement de tresorerie (acompte, avance, saisie) : pas un revenu, n'y entre pas (Q 2.12).
    Mouvement,
}

impl crate::fiche::FormeDeCase for socle::grandeurs::Signe {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
}

socle::noms_fermes! {
    /// LA SORTE DSN D'UNE RUBRIQUE, un mot du logiciel que `dsn_type` ecrit a la place d'un type de remuneration de la
    /// norme : une prime, une absence. Rien ne l'applique (`docs/RUBRIQUES.md`, « Les champs que rien n'applique »).
    //
    // Sorte DSN d'une rubrique : le `dsn_type` qui la porte : `DsnTypeDeRubrique` ; un mot du logiciel, `prime` ou
    // `absence`, que le `dsn_type` d'une rubrique écrit à la place d'un type de rémunération de la norme (`010`, `017`
    // : `TypeDeRemuneration`, l'autre notion) ; une liste du logiciel (`socle::noms_fermes!`). Le champ porte l'une ou
    // l'autre (`DsnTypeDeRubrique`, écrit par son texte, un autre texte se refuse) ; rien ne l'applique
    // (`docs/RUBRIQUES.md`, § 5) : seule la page le montre. Que portent `rubriques-base.json`,
    // `config/rubriques-compagnie.json` et la rubrique de la page.
    SorteDsnDeRubrique, "Sorte DSN d'une rubrique" {
        Prime = "prime",
        Absence = "absence",
    }
}

/// LE `dsn_type` D'UNE RUBRIQUE : un type de remuneration de la norme (`010`, `017` ;
/// `natures::TypeDeRemuneration`), ou une sorte du logiciel (`prime`, `absence` ; `SorteDsnDeRubrique`). Il s'ecrit par
/// son texte, et se lit en l'un ou l'autre ; un autre texte se refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsnTypeDeRubrique {
    Remuneration(crate::natures::TypeDeRemuneration),
    Sorte(SorteDsnDeRubrique),
}

impl crate::fiche::FormeDeCase for DsnTypeDeRubrique {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
}

impl serde::Serialize for DsnTypeDeRubrique {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            DsnTypeDeRubrique::Remuneration(t) => s.serialize_str(t.code()),
            DsnTypeDeRubrique::Sorte(o) => s.serialize_str(o.nom()),
        }
    }
}

impl<'de> serde::Deserialize<'de> for DsnTypeDeRubrique {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = <String as serde::Deserialize>::deserialize(d)?;
        match (crate::natures::TypeDeRemuneration::du_code(&texte), SorteDsnDeRubrique::du_nom(&texte)) {
            (Some(t), _) => Ok(DsnTypeDeRubrique::Remuneration(t)),
            (None, Some(o)) => Ok(DsnTypeDeRubrique::Sorte(o)),
            (None, None) => Err(serde::de::Error::custom(format!(
                "dsn_type inconnu : {}. Un type de rémunération de la norme (S21.G00.51.011), ou : {}.",
                repr(&texte),
                SorteDsnDeRubrique::TOUTES.iter().map(|o| o.nom()).collect::<Vec<_>>().join(", ")
            ))),
        }
    }
}

/// CE QU'UNE RUBRIQUE COMPTE POUR LES DROITS DES ANNEXES VIII ET X (`compte_pour` de `rubriques-base.json`) : ses heures
/// et son montant, ou ses heures pour l'ouverture des droits seulement. Une liste du logiciel ; une autre valeur se
/// refuse a la lecture de la rubrique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComptePour {
    DroitsEtMontant,
    OuvertureDesDroits,
}

impl ComptePour {
    /// Son nom ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            ComptePour::DroitsEtMontant => "droits_et_montant",
            ComptePour::OuvertureDesDroits => "ouverture_des_droits",
        }
    }
}

impl crate::fiche::FormeDeCase for ComptePour {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
}

/// UNE CASE QU'UNE RUBRIQUE FAIT SAISIR sur sa ligne (`saisie` de `rubriques-base.json`) : la quantite, le taux, les
/// heures, les jours (les dates de la ligne), la base, le taux de majoration, le mois qu'un rappel de salaire corrige, le
/// montant, le genre d'un avantage en nature. Une liste du logiciel, relevee dans `rubriques-base.json` ; une autre case
/// se refuse a la lecture de la rubrique. Leur ordre est celui de la ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseSaisie {
    Quantite,
    Taux,
    Heures,
    Jours,
    Base,
    TauxMajoration,
    MoisRappele,
    Montant,
    Genre,
}

impl CaseSaisie {
    /// Son nom ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            CaseSaisie::Quantite => "quantite",
            CaseSaisie::Taux => "taux",
            CaseSaisie::Heures => "heures",
            CaseSaisie::Jours => "jours",
            CaseSaisie::Base => "base",
            CaseSaisie::TauxMajoration => "taux_majoration",
            CaseSaisie::MoisRappele => "mois_rappele",
            CaseSaisie::Montant => "montant",
            CaseSaisie::Genre => "genre",
        }
    }
}

impl crate::fiche::FormeDeCase for CaseSaisie {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Choix;
}

/// D'OU VIENT UNE RUBRIQUE : livree avec le logiciel (`rubriques-base.json`), ou propre a la compagnie
/// (`config/rubriques-compagnie.json`). Une liste du logiciel, ecrite `base`, `compagnie`.
///
/// Origine d'une rubrique : livrée (`base`) ou propre à la compagnie (`compagnie`) ; le catalogue la pose à sa
/// construction, la rubrique rendue l'écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrigineDeRubrique {
    Base,
    Compagnie,
}

/// LE CODE D'UNE RUBRIQUE : sa cle dans `rubriques` ou `au_mois` de `donnees/rubriques-base.json`, ou dans
/// `config/rubriques-compagnie.json` pour une rubrique propre a la compagnie ; une ligne de paie le porte pour dire de
/// quelle rubrique elle est. Il se lit d'un fichier ou d'une charge (`lire`, ou `serde` : la meme chaine). Une cle du
/// logiciel, et la compagnie nomme les siennes : un code n'est jamais vide ; rien de plus ne vaut pour tous les codes
/// qui existent. Un code que le moteur compose lui-meme est une
/// constante (`du_moteur`), construite sans echec ; un code lu d'une donnee se lit (`lire`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CodeDeRubrique(std::borrow::Cow<'static, str>);

impl socle::valeur_de_texte::Designation for Unite {}

impl socle::valeur_de_texte::Designation for CodeDeRubrique {}

impl socle::valeur_de_texte::Designation for RegleDeRubrique {}

impl CodeDeRubrique {
    /// Le code ecrit `texte` ; vide, il se refuse.
    pub fn lire(texte: &str) -> R<CodeDeRubrique> {
        if texte.is_empty() {
            return Err(socle::refus!("code de rubrique vide"));
        }
        Ok(CodeDeRubrique(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// LE CODE D'UNE RUBRIQUE QUE LE MOTEUR COMPOSE, ecrit en Rust : une constante (`const X: CodeDeRubrique =
    /// CodeDeRubrique::du_moteur("…")`), dont le compilateur refuse un code vide.
    pub const fn du_moteur(code: &'static str) -> CodeDeRubrique {
        assert!(!code.is_empty(), "code de rubrique vide");
        CodeDeRubrique(std::borrow::Cow::Borrowed(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CodeDeRubrique {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CodeDeRubrique {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CodeDeRubrique> {
        CodeDeRubrique::lire(&s)
    }
}

impl From<CodeDeRubrique> for String {
    fn from(c: CodeDeRubrique) -> String {
        c.0.into_owned()
    }
}

/// LA RUBRIQUE DONT UNE LIGNE SUIT LA REGLE (Leandre, 02/12/2026 : « La copie se paie et se déclare exactement comme
/// l'originale, seul son nom change ») : le code de l'originale pour une copie de la compagnie
/// (`RubriqueDatee::copie_de`), le sien pour toute autre rubrique. Reconnaitre une rubrique que le moteur connait par son
/// code (une constante comme `CACHET`, une rubrique qu'une convention ou le plan comptable cite) ne se fait qu'avec elle :
/// elle ne se compare qu'a elle-meme, jamais au `CodeDeRubrique` d'une ligne, et ne s'obtient d'une ligne que par
/// `Regles::de` (ou `regle_de`, `Rubrique::regle`), qui lisent les copies de la compagnie. Une donnee qui cite une
/// rubrique (une convention, un plan comptable) la lit telle quelle : ce qu'elle cite est une regle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct RegleDeRubrique(CodeDeRubrique);

/// LES RUBRIQUES QU'UN TEXTE NOMME, chacune avec les mots par lesquels il la dit : une rubrique que sa phrase ne dit pas ne
/// se lit pas.
#[derive(Debug, Clone)]
pub struct RubriquesDites(Vec<RubriqueDite>);

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RubriqueDite {
    rubrique: RegleDeRubrique,
    mots: String,
}

impl RubriquesDites {
    pub fn nomme(&self, r: &RegleDeRubrique) -> bool {
        self.0.iter().any(|x| x.rubrique == *r)
    }
}

impl socle::valeur_de_texte::ValeurDeTexte for RubriquesDites {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<RubriquesDites, D::Error> {
        Vec::deserialize(d).map(RubriquesDites)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.0.iter().all(|x| socle::valeur_de_texte::mots_dits_dans(texte, &x.mots))
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        self.0.iter().all(|x| textes.iter().any(|t| socle::valeur_de_texte::mots_dits_dans(t, &x.mots)))
    }
}

impl RegleDeRubrique {
    /// LA REGLE D'UNE RUBRIQUE QUE LE MOTEUR CONNAIT, ecrite en Rust : une constante.
    pub const fn du_moteur(code: &'static str) -> RegleDeRubrique {
        RegleDeRubrique(CodeDeRubrique::du_moteur(code))
    }

    /// LE CODE DE LA RUBRIQUE QUI PORTE CETTE REGLE, pour composer une ligne de cette rubrique ou la lire au catalogue ;
    /// jamais pour reconnaitre la rubrique d'une ligne (une copie a son propre code : `Regles::de`).
    pub fn code(&self) -> &CodeDeRubrique {
        &self.0
    }
}

impl std::fmt::Display for RegleDeRubrique {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// La rubrique du cachet : celle que les annexes VIII et X convertissent en heures (`cumul::Constantes`), celle dont
/// l'import lit le nombre et le taux. Qu'elle paie une representation, sa place le dit (`travail_du_spectacle`).
pub const CACHET: RegleDeRubrique = RegleDeRubrique::du_moteur("cachet");

/// La rubrique de l'heure de travail d'un intermittent.
pub const HEURE: RegleDeRubrique = RegleDeRubrique::du_moteur("heure");

/// La rubrique d'un trop-percu retenu sur une paie : sa limite est celle de `trop_percu::plafond`.
pub const TROP_PERCU: RegleDeRubrique = RegleDeRubrique::du_moteur("trop_percu");

/// La rubrique du service de repetition.
pub const REPETITION: RegleDeRubrique = RegleDeRubrique::du_moteur("repetition");

/// Une forme de paie : ce que le bulletin appelle une ligne.
///
/// Rubrique : une ligne du catalogue de paie ; `droit::catalogue::Rubrique` est sa définition. Son code,
/// `CodeDeRubrique` (`droit/src/catalogue.rs`), que portent une ligne de paie (`engagement::ligne`), une ligne du brut
/// (`LigneBrut.code`), une prime saisie, une ligne imprimée d'un bulletin importé ; un code que le moteur compose sans
/// jamais le reconnaître est une constante (`CodeDeRubrique::du_moteur`).
#[derive(Debug, Clone, PartialEq)]
pub struct Rubrique {
    pub code: CodeDeRubrique,
    pub libelle: String,
    pub unite: Unite,
    pub nature: NatureDeRubrique,
    pub saisie: Vec<CaseSaisie>,
    pub soumis: bool,
    pub imposable: bool,
    pub conges_spectacles: bool,
    /// LE TEXTE DEPOSE QUI LA FONDE, de la forme du fondement d'un taux (`source::Fondement`) : une rubrique livree
    /// l'ecrit dans `fondement` de `rubriques-base.json`, sans quoi elle ne se lit pas ; vide pour une rubrique de la
    /// compagnie, qui ne l'ecrit pas (`ChampsRubrique` n'a pas cette case).
    pub fondement: Option<crate::source::Fondement>,
    pub sens: socle::grandeurs::Signe,
    pub heures_forfait: Option<socle::grandeurs::HeuresParUnite>,
    pub plafond: Option<Unite>,
    pub aem: Option<Unite>,
    pub dsn_type: Option<DsnTypeDeRubrique>,
    pub dsn_autres_bruts: Option<crate::autre_revenu_brut::AutreElementDeRevenuBrut>,
    pub annexe: Option<crate::emplois::AnnexeChomage>,
    pub compte_pour: ComptePour,
    pub salaire_de_base: bool,
    pub retabli: bool,
    pub suspension: bool,
    pub arret_de_travail: bool,
    pub conges_pris: bool,
    pub dsn_bloc52: Option<crate::type_de_prime::TypeDePrime>,
    /// SA PIECE : `Piece::Permanent` pour une rubrique livree rangee dans `au_mois` de `rubriques-base.json`, que seul le
    /// calcul d'un contrat paye au mois paie, quand ses autres cases ne le disent pas : l'indemnite de conges d'un
    /// permanent (la caisse des Conges Spectacles paie ceux d'un intermittent, C. trav. D. 7121-38), les indemnites
    /// journalieres que la compagnie subrogee reverse (la subrogation est une case des permanents).
    pub piece: Option<Piece>,
    /// SES HEURES SONT DEJA COMPTEES par une ligne de travail : une rubrique livree rangee dans `heures_deja_comptees` de
    /// `rubriques-base.json` (`HeuresDejaComptees`). Ses lignes ne comptent aucune heure (`heures_par_unite`).
    pub heures_deja_comptees: bool,
    /// La part du salaire perdu que l'assiette des Conges Spectacles garde, dit le regime d'une maladie ordinaire
    /// (`RegimeDeRubrique::part_perdue_aux_conges_spectacles`).
    pub part_perdue_aux_conges: Option<socle::grandeurs::Coefficient>,
    /// ELLE PAIE LA RUPTURE D'UN CONTRAT A DUREE INDETERMINEE : une rubrique livree rangee dans `ruptures_d_un_cdi` de
    /// `rubriques-base.json` (`RuptureDUnCdi`). Lue par `hors_d_un_contrat_d_usage`.
    pub rupture_d_un_cdi: bool,
    /// ELLE PAIE UNE PRIME OU UNE GRATIFICATION DE CARACTERE ANNUEL : une rubrique livree rangee dans `primes_annuelles`
    /// de `rubriques-base.json` (`PrimeAnnuelle`). Lue par un seul chemin, le salaire de reference des indemnites de fin
    /// de contrat (`engagement::solde`, `droit::permanents::BrutDuMoisDeReference`).
    pub prime_annuelle: bool,
    pub origine: OrigineDeRubrique,
    /// Ce que la ligne fait, que l'ecran dit sous elle quand son nom ne le dit pas (l'acompte).
    pub dit: Option<String>,
    /// ELLE N'EST PLUS PROPOSEE a une ligne neuve (`engagement::proposees`) ; une ligne qui la porte deja se lit, se calcule
    /// et se garde telle qu'elle s'ecrivait. La `note` de sa fiche dit pourquoi. Le fichier qui ne l'ecrit pas la propose.
    pub hors_des_choix: bool,
    /// LA RUBRIQUE DONT ELLE EST LA COPIE (`RubriqueDatee::copie_de`) : elle se paie et se declare comme elle, sous son
    /// nom ; ce que la livraison dit de l'originale par son code (`travail_du_spectacle`, `ne_change_pas_le_contrat`) vaut
    /// pour la copie (`regle_de`). Aucune : elle ne copie rien.
    pub copie_de: Option<CodeDeRubrique>,
}

impl Rubrique {
    /// ELLE SE CHOISIT SUR UNE CARTE : elle a une case a saisir, n'est pas sortie des choix, et n'est pas de celles que le
    /// calcul d'un salarie au mois pose lui-meme (`rubrique_a_saisir`). Seule une telle rubrique se propose a une ligne
    /// (`engagement::proposees`) et se copie (`RubriquesDeLaCompagnie::copier`).
    pub fn se_choisit(&self) -> bool {
        !self.saisie.is_empty() && !self.hors_des_choix && self.piece.is_none()
    }

    /// LA REGLE QU'ELLE SUIT : celle de son originale pour une copie, la sienne sinon (`RegleDeRubrique`).
    pub fn regle(&self) -> RegleDeRubrique {
        // Une rubrique qui n'est la copie d'aucune suit ses propres regles.
        RegleDeRubrique(match &self.copie_de {
            Some(originale) => originale.clone(),
            None => self.code.clone(),
        })
    }

    /// Elle se copie : elle se choisit sur une carte (`se_choisit`).
    fn se_copie(&self) -> bool {
        self.se_choisit()
    }

    /// Les refus d'une rubrique mal formee.
    fn verifier(&self) -> R<()> {
        let code = &self.code;
        if self.conges_spectacles && !self.soumis {
            return Err(mal_decrite(code, format!(
                "Rubrique {} : `conges_spectacles` sans `soumis`. Les Congés \
                 Spectacles sont une cotisation : leur assiette ne peut pas \
                 dépasser ce qui entre dans l'assiette des cotisations.", repr(code.as_str()))));
        }
        if self.heures_forfait.is_some() && self.unite == Unite::Heure {
            return Err(mal_decrite(code, format!(
                "Rubrique {} : `heures_forfait` sur une rubrique dont l'unité \
                 est l'heure. Les heures y sont un fait, pas un forfait : \
                 elles compteraient deux fois.", repr(code.as_str()))));
        }
        Ok(())
    }

    /// Ce qu'une ligne de cette rubrique, hors assiette, est pour le montant net social : la nature le dit
    /// (`frais`, `indemnite`, `retenue`). Une autre nature ne le dit pas d'une ligne hors assiette (une prime, un
    /// salaire exoneres sont-ils un revenu ? un avantage en nature hors assiette, quoi ?) : refus, regle 1.
    pub fn hors_assiette(&self) -> R<HorsAssiette> {
        match self.nature {
            NatureDeRubrique::Frais => Ok(HorsAssiette::Frais),
            NatureDeRubrique::Indemnite => Ok(HorsAssiette::Revenu),
            NatureDeRubrique::Retenue => Ok(HorsAssiette::Mouvement),
            // Une gratification « en espèces ou en nature » (fiche net-entreprises 1332), donc une remuneration.
            NatureDeRubrique::AvantageNature if RubriqueDuMois::AvantageDansLaFranchise.nomme(&self.code) => Ok(HorsAssiette::Revenu),
            autre => Err(mal_decrite(&self.code, format!(
                "Rubrique {} : hors assiette (`soumis` faux) et de nature {}. Le montant net social \
                 (S21.G00.58.004, bulletin) ne sait pas si cette ligne est un revenu, un remboursement de frais \
                 ou un mouvement de trésorerie, et ne le devine pas. Hors assiette, la nature doit être `frais` \
                 (remboursement de frais professionnels : hors du montant net social), `indemnite` (une somme \
                 versée à l'occasion du travail, exonérée ou non : dans le montant net social) ou `retenue` \
                 (acompte, avance, saisie : hors du montant net social).",
                repr(self.code.as_str()), repr(autre.cle())))),
        }
    }

    /// La population a laquelle la rubrique est reservee : au mois, a l'activite, ou aucune.
    pub fn reservee_a(&self) -> Option<crate::natures::Paie> {
        if self.salaire_de_base
            || self.retabli
            || self.suspension
            || self.arret_de_travail
            || self.conges_pris
            || self.dsn_bloc52.is_some()
            || self.piece == Some(Piece::Permanent)
        {
            return Some(crate::natures::Paie::Mensuelle);
        }
        if self.unite == Unite::Cachet {
            return Some(crate::natures::Paie::Activite);
        }
        None
    }

    /// POURQUOI UNE LIGNE DE CETTE RUBRIQUE NE SE PAIE PAS SUR UN CONTRAT D'USAGE (`HorsDUnContratDUsage`), ou `None` : elle
    /// s'y paie. Un texte le dit (`rupture_d_un_cdi`), ou le calcul d'un contrat d'usage ne sait pas la payer : elle est
    /// une piece du salarie au mois (`Piece::Permanent`), le salaire d'un mois (`salaire_de_base`), des conges pris
    /// (`conges_pris`), ou ce qu'une absence ou un arret en retire (`suspension`, `arret_de_travail`). Le maintien de
    /// salaire (`retabli` seul) est un salaire, qu'il paie.
    pub fn hors_d_un_contrat_d_usage(&self) -> Option<HorsDUnContratDUsage> {
        if self.rupture_d_un_cdi {
            Some(HorsDUnContratDUsage::RuptureDUnCdi)
        } else if self.piece == Some(Piece::Permanent) {
            Some(HorsDUnContratDUsage::PieceDuSalarieAuMois)
        } else if self.salaire_de_base {
            Some(HorsDUnContratDUsage::SalaireDUnMois)
        } else if self.conges_pris {
            Some(HorsDUnContratDUsage::CongesPris)
        } else if self.suspension || self.arret_de_travail {
            Some(HorsDUnContratDUsage::RetenueSurLeMois)
        } else {
            None
        }
    }

    /// Le statut auquel la rubrique est reservee : le service et le cachet ne sont des unites de paie que pour un
    /// artiste. Les conventions payent au service les repetitions des artistes (1285, art. X.3.2 C et X.3.3,
    /// `atelier/reference/sources/kali-1285-x3-remuneration-artistes-20260929.md`) et au cachet leurs representations
    /// (3090, titre VII « Salaires minimaux », KALIARTI000049099195 de `conventions/` : « Artistes … Rémunération au
    /// cachet ») ; un technicien y est paye a l'heure, a la journee, a la semaine ou au mois (1285, titre VI,
    /// `kali-1285-titre-vi-duree-du-travail-20261102.md` ; 3090, titre III, art. 3.2, KALIARTI000028930755 : des services
    /// indivisibles comptes en heures, et le titre VII : « Techniciens … par heure, par mois » ; les grilles des
    /// techniciens de `minima-conventionnels.json`, aucune au service ni au cachet). L'assurance chomage ne connait le
    /// cachet que des artistes : annexe X, art. 3 (« Lorsque l'activité des artistes est déclarée sous la forme de
    /// cachets ») ; l'annexe VIII, celle des techniciens, ne compte que des heures (art. 3,
    /// `plafond-intermittents/unedic-annexe10-convention-20241115.txt`, `…annexe8…`).
    pub fn reservee_au_statut(&self) -> Option<crate::fiche::Statut> {
        matches!(self.unite, Unite::Service | Unite::Cachet).then_some(crate::fiche::Statut::Artiste)
    }

    /// CE EN QUOI SE DECLARE LE TRAVAIL QU'UNE LIGNE DE CETTE RUBRIQUE PAIE : un salaire au cachet, en cachets ; un
    /// salaire a l'heure, a la journee, a la semaine, au mois ou au service, en heures (annexes VIII et X, art. 3) ;
    /// rien pour ce qui ne paie pas de travail, ni un frais, ni une indemnite, ni une prime, ni une majoration (un
    /// pourcentage) ou un forfait. Une unite ou une nature neuve dit ici de quel cote elle est.
    pub fn declaree_en(&self) -> Option<DeclareeEn> {
        match self.nature {
            NatureDeRubrique::Salaire => match self.unite {
                Unite::Cachet => Some(DeclareeEn::Cachets),
                Unite::Heure | Unite::Jour | Unite::Semaine | Unite::Mois | Unite::Service => Some(DeclareeEn::Heures),
                Unite::Forfait | Unite::Pourcentage => None,
            },
            NatureDeRubrique::Frais | NatureDeRubrique::AvantageNature | NatureDeRubrique::Indemnite | NatureDeRubrique::Prime | NatureDeRubrique::Retenue | NatureDeRubrique::Absence | NatureDeRubrique::Mention => None,
        }
    }

    /// Une ligne de cette rubrique doit dire ses heures : `heures` est dans
    /// sa `saisie` et aucun forfait n'en tient lieu (le service de repetition,
    /// la journee, la semaine, le mois, l'absence a la journee). Le catalogue
    /// le dit (`_heures` de `rubriques-base.json`) : « partout ailleurs les
    /// heures sont saisies, parce qu'elles sont un fait elles aussi ». Une
    /// ligne qui les tait se refuse (`engagement::engagements`) :
    /// sans elle, [`Rubrique::heures`] compterait zero en silence.
    pub fn heures_a_saisir(&self) -> bool {
        self.heures_forfait.is_none() && self.saisie.contains(&CaseSaisie::Heures)
    }

    /// Les heures par unite qu'une ligne de cette rubrique compte : le forfait l'emporte, sinon celles que la ligne
    /// dit ; `None` : aucune (la quantite d'une ligne a l'heure compte alors ses heures, une autre n'en compte aucune :
    /// `engagement::ligne::QuantiteDeLigne::heures`). Une rubrique qui demande ses heures et ne les a pas recues : la
    /// saisie qui la porte a deja ete refusee ([`Rubrique::heures_a_saisir`]).
    ///
    /// Le `heures` d'une ligne de paie, comme `heures_forfait`, compte les heures PAR UNITE : 14 services de 4 h. Un mois
    /// de permanent : la quotite du contrat par mois entier (`conges::lignes_du_mois`).
    ///
    /// UNE RUBRIQUE DONT LES HEURES SONT DEJA COMPTEES (`heures_deja_comptees`) : zero heure par unite, le seul chemin qui
    /// le lise ; tout compte d'heures d'une ligne passe par ici (`engagement::LignePaie::heures_comptees`, les heures des
    /// annexes de la paie, la duree quotidienne), et aucune de ses heures n'y entre.
    pub fn heures_par_unite(&self, saisies: Option<socle::grandeurs::HeuresParUnite>) -> Option<socle::grandeurs::HeuresParUnite> {
        if self.heures_deja_comptees {
            return Some(socle::grandeurs::HeuresParUnite::ZERO);
        }
        self.heures_forfait.or(saisies)
    }
}

// ------------------------------------------------------------------- lecture

/// Le refus d'une rubrique qui ne se construit pas : la phrase, et ce qui ne va pas a part.
#[track_caller]
fn mal_decrite(code: &CodeDeRubrique, detail: String) -> socle::echec::Echec {
    socle::echec::refus_avec(format!(socle::du_logiciel!("La rubrique {} est mal décrite."), repr(code.as_str())),Lieu { detail: Some(detail), ..Lieu::default() })
}

socle::donnee_livree! {
    /// `rubriques-base.json`, entier : ses notes, les annexes VIII et X, les rubriques livrees (chacune une fiche que la
    /// compagnie peut ajuster case par case, `ChampsRubrique`).
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Base {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
        /// LES REGIMES (`RegimeDeRubrique`), chacun sous son nom : une rubrique livree nomme le sien.
        regimes: std::collections::BTreeMap<NomDeRegime, RegimeDeRubrique>,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        rubriques: Vec<(CodeDeRubrique, RubriqueLivree)>,
        /// LA PIECE D'UN SALARIE AU MOIS (`fiche::Piece::Permanent`) : les rubriques que seul le calcul d'un contrat paye au
        /// mois paie, rangees a part. Leur place dit leur piece ; aucune case ne la dit.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        au_mois: Vec<(CodeDeRubrique, RubriqueLivree)>,
        /// LES RUBRIQUES QUI NE CHANGENT PAS LE CONTRAT (`HorsDuContrat`), chacune avec le texte qui le fonde : leur place le
        /// dit, aucune case de la rubrique (une case, la compagnie pourrait la poser, et datee : ce que le contrat compare
        /// dependrait du jour). Lues par un seul chemin, `ne_change_pas_le_contrat`.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        hors_du_contrat: Vec<(CodeDeRubrique, HorsDuContrat)>,
        /// LES RUBRIQUES DONT LES HEURES SONT DEJA COMPTEES par une ligne de travail (`HeuresDejaComptees`), chacune avec le
        /// texte qui le fonde : leur place le dit, aucune case (la compagnie ne la poserait pas, datee). Lues par un seul
        /// chemin, `Rubrique::heures_par_unite`.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        heures_deja_comptees: Vec<(CodeDeRubrique, HeuresDejaComptees)>,
        /// LES RUBRIQUES DE LA RUPTURE D'UN CONTRAT A DUREE INDETERMINEE (`RuptureDUnCdi`), chacune avec le texte qui le fonde :
        /// leur place le dit. Lues par un seul chemin, `Rubrique::hors_d_un_contrat_d_usage`.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        ruptures_d_un_cdi: Vec<(CodeDeRubrique, RuptureDUnCdi)>,
        /// LES RUBRIQUES D'UNE PRIME OU D'UNE GRATIFICATION DE CARACTERE ANNUEL (`PrimeAnnuelle`), chacune avec le texte qui
        /// le fonde : leur place le dit. Lues par un seul chemin, le salaire de reference (`Rubrique::prime_annuelle`).
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        primes_annuelles: Vec<(CodeDeRubrique, PrimeAnnuelle)>,
        /// LES RUBRIQUES QUI PAIENT UNE REPETITION (`PaieUneRepetition`), chacune avec le texte qui le fonde : leur place le
        /// dit. Lues par un seul chemin, `travail_du_spectacle`.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        repetitions: Vec<(CodeDeRubrique, PaieUneRepetition)>,
        /// LES RUBRIQUES DU CACHET DE REPRESENTATION (`CachetDeRepresentation`), chacune avec le texte qui le fonde : leur
        /// place le dit. Lues par un seul chemin, `travail_du_spectacle`.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        representations: Vec<(CodeDeRubrique, CachetDeRepresentation)>,
    }
}

/// UNE RUBRIQUE LIVREE (`rubriques` et `au_mois` de `rubriques-base.json`) : ses cases, celles qu'une compagnie peut
/// ajuster (`ChampsRubrique`), et ce que seule la livraison ecrit : son regime (`RegimeDeRubrique`), d'ou viennent ses cases
/// `soumis`, `imposable` et `conges_spectacles`, et le texte depose qui la fonde (`fondement`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RubriqueLivree {
    #[serde(flatten)]
    cases: ChampsRubrique,
    regime: NomDeRegime,
    fondement: crate::source::Fondement,
}

crate::cle_opaque! {
    /// LE NOM D'UN REGIME (`regimes` de `rubriques-base.json`), que nomme chaque rubrique livree.
    pub struct NomDeRegime, "Le régime d'une rubrique";
}

crate::source::regle! {
    /// CE QU'UN REGIME REPOND A UNE QUESTION, avec le texte qui le dit : `oui`, ou non.
    pub struct ReponseDuRegime {} designe {
        pub oui: bool,
    }
}

crate::source::regle! {
    /// CE QUE LA CAISSE DES CONGES SPECTACLES COMPTE DU SALAIRE PERDU par une absence : cette `part`.
    pub struct PartDuSalairePerdu {
        pub part: socle::grandeurs::Coefficient,
    }
}

crate::source::regles! {
    /// LE REGIME D'UNE RUBRIQUE (`regimes` de `rubriques-base.json`) : ce que devient la somme d'une de ses lignes. Cotise-t-elle
    /// (CSS L. 242-1), s'impose-t-elle (CGI, art. 79 a 83), entre-t-elle dans l'assiette des Conges Spectacles ? Chaque reponse
    /// porte son texte ; sans lui, le regime ne se lit pas, et une rubrique livree sans regime non plus. Une rubrique de la
    /// compagnie dit ses cases elle-meme.
    pub struct RegimeDeRubrique {
        pub soumis: ReponseDuRegime,
        pub imposable: ReponseDuRegime,
        pub conges_spectacles: ReponseDuRegime,
        /// La part du salaire perdu que garde l'assiette des Conges Spectacles, quand une absence ne l'y laisse pas entier.
        pub part_perdue_aux_conges_spectacles: Option<PartDuSalairePerdu>,
        /// La CSG et la CRDS s'y prennent-elles apres l'abattement pour frais professionnels (CSS L. 136-2) ? Une somme qui
        /// cotise le dit toujours ; une autre, quand la CSG s'y prend au taux des salaires.
        pub abattement_de_la_csg: Option<ReponseDuRegime>,
    }
}

/// Les cases d'une rubrique sont celles que la compagnie ajuste (`ChampsRubrique`) ; la seule grandeur qu'elles portent, les
/// heures au forfait, refuse la lecture d'une rubrique livree qui l'ecrit (`livree`).
impl socle::valeur_de_texte::Regle for RubriqueLivree {}

socle::donnee_livree! {
    /// UNE RUBRIQUE DU CACHET DE REPRESENTATION (`representations` de `rubriques-base.json`) : une de ses lignes dit que le
    /// spectacle a ete joue (`TravailDuSpectacle::Representation`). `source` : le texte qui dit que ce qu'elle paie est une
    /// representation.
    ///
    /// Rubrique du cachet de représentation : le cachet) : rangée dans `representations` de `rubriques-base.json` avec le
    /// texte qui le fonde, lue par un seul chemin (`catalogue::travail_du_spectacle`) ; une de ses lignes dit que le
    /// spectacle a été joué, et c'est elle que les grilles de cachets comparent et que leurs paliers comptent
    /// (`engagement::minima`) ; une rubrique de la compagnie n'en est jamais une.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct CachetDeRepresentation {
        pub source: crate::source::Fondement,
    }
}

socle::donnee_livree! {
    /// UNE RUBRIQUE QUI PAIE UNE REPETITION (`repetitions` de `rubriques-base.json`) : le travail de ses lignes repete le
    /// spectacle, il ne le joue pas (`TravailDuSpectacle`). `source` : le texte qui dit que ce qu'elle paie est une repetition.
    ///
    /// Rubrique qui paie une répétition : le cachet de répétition, le service de répétition) : rangée dans `repetitions` de
    /// `rubriques-base.json` avec le texte qui le fonde, lue par un seul chemin (`catalogue::travail_du_spectacle`) ; une
    /// rubrique de la compagnie n'en est jamais une.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct PaieUneRepetition {
        pub source: crate::source::Fondement,
    }
}

socle::donnee_livree! {
    /// UNE RUBRIQUE DONT LES HEURES SONT DEJA COMPTEES (`heures_deja_comptees` de `rubriques-base.json`) : ce que ses lignes
    /// disent en heures, ce sont des heures deja travaillees, que la ligne de travail qui les paie compte deja, ou des heures
    /// chomees (l'activite partielle), qui ne sont pas du travail. Elles n'entrent dans aucun compte d'heures (les heures declarees, celles des annexes VIII et X, celles du mois, les heures
    /// de travail du bulletin, la duree quotidienne) : `Rubrique::heures_par_unite` leur donne zero heure par unite.
    /// `source` : le texte qui dit que ces heures ne s'ajoutent pas au travail.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct HeuresDejaComptees {
        pub source: crate::source::Fondement,
    }
}

socle::donnee_livree! {
    /// UNE RUBRIQUE DE LA RUPTURE D'UN CONTRAT A DUREE INDETERMINEE (`ruptures_d_un_cdi` de `rubriques-base.json`) : le
    /// preavis d'un licenciement, la rupture conventionnelle, le depart ou la mise a la retraite, que le code du travail range
    /// sous son titre « Rupture du contrat de travail à durée indéterminée » (L. 1234-5, L. 1237-7, L. 1237-9, L. 1237-11), et
    /// l'indemnite de L. 1226-14, qu'il retire au contrat a duree determinee (L. 1226-20). Une de ses lignes ne se paie pas sur
    /// un contrat d'usage (`Rubrique::hors_d_un_contrat_d_usage`). L'indemnite de licenciement n'en est pas : la rupture d'un
    /// contrat a duree determinee pour inaptitude ouvre droit a une indemnite au moins egale (L. 1226-4-3). `source` : le texte
    /// qui le dit.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct RuptureDUnCdi {
        pub source: crate::source::Fondement,
    }
}

socle::donnee_livree! {
    /// UNE RUBRIQUE D'UNE PRIME OU D'UNE GRATIFICATION DE CARACTERE ANNUEL (`primes_annuelles` de `rubriques-base.json`) :
    /// ce qu'une de ses lignes paie couvre l'annee. Le tiers des trois derniers mois du salaire de reference ne la prend
    /// qu'a due proportion (C. trav. R. 1234-4, 2° : « toute prime ou gratification de caractère annuel ou exceptionnel,
    /// versée au salarié pendant cette période, n'est prise en compte que dans la limite d'un montant calculé à due
    /// proportion », `atelier/reference/sources/code-du-travail/articles-20261110.md` ;
    /// `droit::permanents::BrutDuMoisDeReference`). `source` : le texte qui dit qu'elle est annuelle.
    ///
    /// Rubrique d'une prime ou d'une gratification de caractère annuel : rangée dans `primes_annuelles` de
    /// `rubriques-base.json` avec le texte qui le fonde (C. trav. R. 1234-4, 2°) : la « Gratification annuelle »
    /// (`gratification_annuelle`), lue par un seul chemin (`Rubrique::prime_annuelle`, le salaire de référence d'une
    /// indemnité de fin de contrat, `BrutDuMoisDeReference`).
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct PrimeAnnuelle {
        pub source: crate::source::Fondement,
    }
}

/// POURQUOI UNE LIGNE NE SE PAIE PAS SUR UN CONTRAT D'USAGE (`Rubrique::hors_d_un_contrat_d_usage`) : un texte le dit, ou
/// le calcul d'un contrat d'usage ne sait pas la payer. Le refus de la ligne le dit (`engagement`, sur sa carte seule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorsDUnContratDUsage {
    /// Elle paie la rupture d'un contrat a duree indeterminee (`RuptureDUnCdi`, son texte).
    RuptureDUnCdi,
    /// Le moteur la pose dans la paie d'un salarie au mois (`Piece::Permanent` : la subrogation, l'indemnite de conges) ;
    /// le calcul d'un contrat d'usage ne la compose pas.
    PieceDuSalarieAuMois,
    /// Le salaire d'un mois : le calcul d'un contrat d'usage paie les jours, heures, services ou cachets de ses lignes, il
    /// ne compose pas de salaire au mois (ni son prorata d'un mois commence ou fini en cours).
    SalaireDUnMois,
    /// Des conges pris : le calcul d'un contrat d'usage ne tient pas de compteur de conges.
    CongesPris,
    /// Ce qu'une absence ou un arret retire d'un salaire du mois (les indemnites journalieres brutes comprises) : le calcul
    /// d'un contrat d'usage n'a pas de salaire du mois d'ou le retirer.
    RetenueSurLeMois,
}

socle::donnee_livree! {
    /// UNE RUBRIQUE QUI NE CHANGE PAS LE CONTRAT (`hors_du_contrat` de `rubriques-base.json`) : ce qu'une de ses lignes paie
    /// ou dit est un effet de la convention ou de la loi, que la paie de la periode porte, et non une clause que le salarie
    /// signe. Ses lignes n'entrent pas dans ce que le contrat compare (`engagement::etats` : aucun avenant) ; un contrat
    /// fabrique apres elles les imprime avec le reste de la paie ; la paie et les declarations les lisent comme les autres.
    /// `source` : le texte qui fait de ce droit un effet de la convention (ou de la loi), et non une clause.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct HorsDuContrat {
        pub source: crate::source::Fondement,
    }
}

impl Base {
    /// Chaque rubrique livree avec ce que la livraison dit d'elle : sa piece (la sienne pour celles qui sont rangees dans
    /// `au_mois`), si ses heures sont deja comptees (`heures_deja_comptees`), ce que son regime repond, et son fondement.
    fn rangees(self) -> R<Vec<(CodeDeRubrique, ChampsRubrique, Place)>> {
        let comptees: Vec<CodeDeRubrique> = self.heures_deja_comptees.into_iter().map(|(c, _)| c).collect();
        let ruptures: Vec<CodeDeRubrique> = self.ruptures_d_un_cdi.into_iter().map(|(c, _)| c).collect();
        let annuelles: Vec<CodeDeRubrique> = self.primes_annuelles.into_iter().map(|(c, _)| c).collect();
        let regimes = self.regimes;
        let rangee = |c: CodeDeRubrique, v: RubriqueLivree, piece: Option<Piece>| {
            let faute = || socle::echec::livree(&const { socle::fichiers::CheminRelatif::du_moteur("rubriques-base.json") }, c.as_str());
            let regime = regimes.get(&v.regime).ok_or_else(faute)?;
            let csg_sans_abattement = match &regime.abattement_de_la_csg {
                Some(r) => !r.oui,
                None if regime.soumis.oui => return Err(faute()),
                None => false,
            };
            let mut cases = v.cases;
            for (case, reponse) in [(&mut cases.soumis, &regime.soumis), (&mut cases.imposable, &regime.imposable), (&mut cases.conges_spectacles, &regime.conges_spectacles)] {
                if case.replace(reponse.oui).is_some() {
                    return Err(faute());
                }
            }
            let place = Place {
                piece,
                heures_deja_comptees: comptees.contains(&c),
                rupture_d_un_cdi: ruptures.contains(&c),
                prime_annuelle: annuelles.contains(&c),
                csg_sans_abattement,
                part_perdue_aux_conges: regime.part_perdue_aux_conges_spectacles.as_ref().map(|p| p.part),
                fondement: Some(v.fondement),
            };
            Ok((c, cases, place))
        };
        let communes = self.rubriques.into_iter().map(|(c, v)| rangee(c, v, None));
        let au_mois = self.au_mois.into_iter().map(|(c, v)| rangee(c, v, Some(Piece::Permanent)));
        communes.chain(au_mois).collect()
    }
}

/// CE QUE LA LIVRAISON DIT D'UNE RUBRIQUE LIVREE dans `rubriques-base.json`, hors de ses cases : sa piece (`au_mois`), si
/// ses heures sont deja comptees (`heures_deja_comptees`), et le texte qui la fonde (`fondement`). Une rubrique de la
/// compagnie n'a rien de cela ; celle qu'elle ajuste le garde.
#[derive(Debug, Clone, Default)]
struct Place {
    piece: Option<Piece>,
    heures_deja_comptees: bool,
    rupture_d_un_cdi: bool,
    prime_annuelle: bool,
    csg_sans_abattement: bool,
    part_perdue_aux_conges: Option<socle::grandeurs::Coefficient>,
    fondement: Option<crate::source::Fondement>,
}

/// `rubriques-base.json`, livre : ses rubriques livrees.
#[cfg(test)]
const RUBRIQUES_BASE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("rubriques-base.json");

/// Le texte de `rubriques-base.json`, rangé dans le programme.
const RUBRIQUES_LIVREES: &str = include_str!("../../../../logiciel/donnees/rubriques-base.json");

/// Ce que `rubriques-base.json` doit tenir, au-dela de sa forme : la piece d'un salarie au mois est celle que le calcul
/// compose, et une rubrique qui ne change pas le contrat est une rubrique livree, hors de cette piece. Rangé dans le
/// programme, le fichier ne change plus apres la compilation : il se controle dans la suite
/// (`les_rubriques_livrees_se_tiennent`), avant qu'un binaire ne parte.
#[cfg(test)]
#[test]
fn les_rubriques_livrees_se_tiennent() {
    let b: Base = match socle::forme::lire_texte(RUBRIQUES_LIVREES, "rubriques-base.json") {
        Ok(b) => b,
        Err(e) => panic!("{}", e),
    };
    if let Err(e) = verifiee(&b) {
        panic!("{}", e);
    }
}

#[cfg(test)]
fn verifiee(b: &Base) -> R<()> {
    let faute = |cle: &str, detail: String| {
        socle::echec::refus_avec(
            socle::du_logiciel!("Les rubriques livrées avec le logiciel (rubriques-base.json) sont mal décrites.").to_string(),
            socle::echec::Lieu { fichier: Some(RUBRIQUES_BASE), cle: Some(cle.into()), detail: Some(detail), ..Default::default() },
        )
    };
    for (cle, codes) in [
        ("hors_du_contrat", b.hors_du_contrat.iter().map(|(c, _)| c).collect::<Vec<_>>()),
        ("heures_deja_comptees", b.heures_deja_comptees.iter().map(|(c, _)| c).collect()),
        ("ruptures_d_un_cdi", b.ruptures_d_un_cdi.iter().map(|(c, _)| c).collect()),
        ("primes_annuelles", b.primes_annuelles.iter().map(|(c, _)| c).collect()),
        ("repetitions", b.repetitions.iter().map(|(c, _)| c).collect()),
        ("representations", b.representations.iter().map(|(c, _)| c).collect()),
    ] {
        for code in codes {
            if !b.rubriques.iter().any(|(c, _)| c == code) && !b.au_mois.iter().any(|(c, _)| c == code) {
                return Err(faute(cle, format!("{} n'est une rubrique ni de `rubriques` ni de `au_mois`", code)));
            }
        }
    }
    // Une ligne repete le spectacle ou le joue, pas les deux.
    if let Some((code, _)) = b.representations.iter().find(|(c, _)| b.repetitions.iter().any(|(r, _)| r == c)) {
        return Err(faute("representations", format!("{} est aussi dans `repetitions`", code)));
    }
    // La piece d'un salarie au mois est celle que le calcul compose (`RubriqueDuMois`) : ni plus, ni moins.
    let rangees: Vec<&str> = b.au_mois.iter().map(|(c, _)| c.as_str()).collect();
    let codes: Vec<CodeDeRubrique> = RubriqueDuMois::TOUTES.iter().map(|r| r.code()).collect();
    let du_calcul: Vec<&str> = codes.iter().map(CodeDeRubrique::as_str).collect();
    if rangees.len() != du_calcul.len() || !rangees.iter().all(|c| du_calcul.contains(c)) {
        return Err(socle::echec::refus_avec(
            socle::du_logiciel!("Les rubriques d'un salarié au mois ne sont pas celles que son calcul compose.").to_string(),
            socle::echec::Lieu {
                fichier: Some(RUBRIQUES_BASE),
                cle: Some("au_mois".into()),
                detail: Some(format!("la section porte {:?}, le calcul compose {:?} (`RubriqueDuMois`)", rangees, du_calcul)),
                ..Default::default()
            },
        ));
    }
    Ok(())
}

/// LES REGLES DES RUBRIQUES D'UNE COMPAGNIE : ses copies, chacune avec le code de son originale
/// (`RubriqueDatee::copie_de` de `config/rubriques-compagnie.json`). La copie ne se date pas : elle vaut a toute date.
/// Elles se tirent du catalogue, de la meme lecture (`Catalogues::regles`, `contexte::LuDeLaCompagnie::regles`), et
/// donnent la regle de chaque ligne (`de`) sans relire le fichier.
#[derive(Debug, Clone)]
pub struct Regles(Arc<Vec<(CodeDeRubrique, CodeDeRubrique)>>);

impl Regles {
    /// LES REGLES D'AVANT TOUTE COPIE : chaque code y suit la sienne. Seule une forme ecrite avant que les rubriques se
    /// copient (Configuration › Rubriques, 02/12/2026) les lit : une ligne de cette forme ne porte jamais une copie.
    pub fn d_avant_les_copies() -> Regles {
        Regles(Arc::new(Vec::new()))
    }

    /// La regle que suit une ligne de la rubrique `code` : celle de son originale pour une copie, la sienne sinon.
    pub fn de(&self, code: &CodeDeRubrique) -> RegleDeRubrique {
        RegleDeRubrique(match self.0.iter().find(|(c, _)| c == code) {
            Some((_, originale)) => originale.clone(),
            None => code.clone(),
        })
    }
}

/// UNE LIGNE QUI SUIT LA REGLE `regle` NE CHANGE-T-ELLE PAS LE CONTRAT ? Oui pour une rubrique livree rangee dans
/// `hors_du_contrat` de `rubriques-base.json` (`HorsDuContrat`), le seul chemin qui le lise, et pour sa copie (`Regles::de`) ;
/// non pour toute autre, celles de la compagnie comprises. Ce que la livraison dit vaut a toute date : ce que le contrat
/// compare ne depend pas du jour.
pub fn ne_change_pas_le_contrat(regle: &RegleDeRubrique) -> R<bool> {
    Ok(livree()?.hors_du_contrat.contains(regle))
}

/// CE QU'UNE LIGNE QUI SUIT LA REGLE `code` FAIT DU SPECTACLE, le seul chemin qui lise `repetitions` et `representations`
/// de `rubriques-base.json` : le repeter, le jouer (un cachet de representation), ou rien de cela (`None` : tout autre
/// travail, un frais, une prime, une rubrique de la compagnie, un code qu'aucune rubrique livree ne porte). Une copie
/// fait ce que fait son originale (`Regles::de`). Ce que la livraison dit vaut a toute date et ne depend d'aucune
/// compagnie : la livraison, rangée dans le programme, se lit une fois (`socle::forme::livree`).
pub fn travail_du_spectacle(code: &RegleDeRubrique) -> R<Option<TravailDuSpectacle>> {
    let l = livree()?;
    Ok(if l.repetitions.contains(code) {
        Some(TravailDuSpectacle::Repetition)
    } else if l.representations.contains(code) {
        Some(TravailDuSpectacle::Representation)
    } else {
        None
    })
}

/// LES RUBRIQUES DE LA PIECE D'UN SALARIE AU MOIS (`au_mois` de `rubriques-base.json`) : seul le calcul d'un contrat
/// paye au mois les compose, avec sa cle (`engagement::LignePaie::du_mois`, qui exige `natures::AuMois`), hors l'activite
/// partielle, qu'un contrat d'usage peut porter ; une carte ne les saisit pas (`rubrique_a_saisir`). Leur code ne s'ecrit en Rust qu'ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RubriqueDuMois {
    /// L'indemnite des conges payes pris (L3141-24 ; la caisse des Conges Spectacles paie ceux d'un intermittent,
    /// D. 7121-38).
    IndemniteCongesPayes,
    /// Les indemnites journalieres que la compagnie subrogee reverse (la subrogation est une case des permanents).
    IjssNettes,
    /// La gratification d'un stagiaire dans la franchise de cotisations (`crate::stage`).
    GratificationDeStage,
    /// La part de sa gratification au-dela de la franchise, qui cotise.
    GratificationDeStageAuDela,
    /// La part d'un avantage en nature d'un stagiaire dans cette franchise, qui ne cotise pas.
    AvantageDansLaFranchise,
    /// La part d'une indemnite de rupture versee quand rien n'est du (une faute grave), qui ne paie rien, pas meme la
    /// CSG : ce qu'un licenciement sans faute aurait donne.
    IndemniteSansCsg,
    /// Ce qu'une indemnite de rupture verse au-dela de ce que la loi et la convention donnent, dans la limite que
    /// l'impot et les cotisations exonerent : elle ne paie que la CSG et la CRDS.
    IndemniteAuDelaDuDu,
    /// Sa part au-dela de cette limite, qui cotise et s'impose comme un salaire.
    IndemniteAuDelaDuDuSoumise,
    /// Sa part que l'impot exonere encore au-dela de ce que les cotisations exonerent (deux plafonds annuels).
    IndemniteAuDelaDesPlafonds,
    /// La part de ces deux dernieres que la loi ou la convention doit : elle se declare en 021, comme le reste du du.
    IndemniteDueAuDelaDesPlafonds,
    /// Ce qu'une rupture conventionnelle verse au-dela du du a qui a droit a une pension : imposable, sans cotiser.
    IndemniteAuDelaImposable,
    /// Avant huit mois d'anciennete, la part de l'indemnite de rupture conventionnelle due que rien n'exonere.
    RuptureConventionnelleSoumise,
    /// L'indemnite d'activite partielle, que la compagnie verse par heure chomee (C. trav. L5122-1, II).
    ActivitePartielle,
}

impl RubriqueDuMois {
    pub const TOUTES: [RubriqueDuMois; 13] = [
        RubriqueDuMois::IndemniteCongesPayes,
        RubriqueDuMois::IjssNettes,
        RubriqueDuMois::GratificationDeStage,
        RubriqueDuMois::GratificationDeStageAuDela,
        RubriqueDuMois::AvantageDansLaFranchise,
        RubriqueDuMois::IndemniteSansCsg,
        RubriqueDuMois::IndemniteAuDelaDuDu,
        RubriqueDuMois::IndemniteAuDelaDuDuSoumise,
        RubriqueDuMois::IndemniteAuDelaDesPlafonds,
        RubriqueDuMois::IndemniteDueAuDelaDesPlafonds,
        RubriqueDuMois::IndemniteAuDelaImposable,
        RubriqueDuMois::RuptureConventionnelleSoumise,
        RubriqueDuMois::ActivitePartielle,
    ];

    /// Le code `code` d'une ligne ecrite est-il le sien ? (Lire une ligne ne la compose pas.)
    pub fn nomme(self, code: &CodeDeRubrique) -> bool {
        self.code() == *code
    }

    /// Le code `code` est-il celui d'une ligne dans la franchise d'un stagiaire, en argent ou en nature ?
    pub fn dans_la_franchise(code: &CodeDeRubrique) -> bool {
        RubriqueDuMois::GratificationDeStage.nomme(code) || RubriqueDuMois::AvantageDansLaFranchise.nomme(code)
    }

    /// Le code `code` est-il celui de ce qu'une indemnite de rupture verse sans qu'un texte le doive ?
    pub fn au_dela_du_du(code: &CodeDeRubrique) -> R<bool> {
        Ok(RubriqueDuMois::IndemniteSansCsg.nomme(code) || (RubriqueDuMois::csg_sans_abattement(code)?
                && ![RubriqueDuMois::RuptureConventionnelleSoumise, RubriqueDuMois::IndemniteDueAuDelaDesPlafonds].iter().any(|r| r.nomme(code))))
    }

    /// Le code `code` est-il celui de la part de cette indemnite qui paie la CSG, exoneree de cotisations ou soumise ? La CSG
    /// et la CRDS s'y prennent sans abattement, dit son regime (`RegimeDeRubrique::abattement_de_la_csg`).
    pub fn csg_sans_abattement(code: &CodeDeRubrique) -> R<bool> {
        Ok(livree()?.rangees.iter().any(|(c, _, place)| c == code && place.csg_sans_abattement))
    }

    /// Son code au catalogue : ne le prennent que les lignes qui la composent, avec la cle (`engagement::LignePaie`).
    pub fn code(self) -> CodeDeRubrique {
        match self {
            RubriqueDuMois::IndemniteCongesPayes => const { CodeDeRubrique::du_moteur("indemnite_conges_payes") },
            RubriqueDuMois::IjssNettes => const { CodeDeRubrique::du_moteur("ijss_nettes") },
            RubriqueDuMois::GratificationDeStage => const { CodeDeRubrique::du_moteur("gratification_stage") },
            RubriqueDuMois::GratificationDeStageAuDela => const { CodeDeRubrique::du_moteur("gratification_stage_au_dela") },
            RubriqueDuMois::AvantageDansLaFranchise => const { CodeDeRubrique::du_moteur("avantage_nature_stage") },
            RubriqueDuMois::IndemniteSansCsg => const { CodeDeRubrique::du_moteur("indemnite_licenciement_sans_csg") },
            RubriqueDuMois::IndemniteAuDelaDuDu => const { CodeDeRubrique::du_moteur("indemnite_licenciement_au_dela") },
            RubriqueDuMois::IndemniteAuDelaDuDuSoumise => const { CodeDeRubrique::du_moteur("indemnite_licenciement_au_dela_soumise") },
            RubriqueDuMois::IndemniteAuDelaDesPlafonds => const { CodeDeRubrique::du_moteur("indemnite_rupture_au_dela_des_plafonds") },
            RubriqueDuMois::IndemniteDueAuDelaDesPlafonds => const { CodeDeRubrique::du_moteur("indemnite_rupture_due_au_dela_des_plafonds") },
            RubriqueDuMois::IndemniteAuDelaImposable => const { CodeDeRubrique::du_moteur("indemnite_rupture_au_dela_imposable") },
            RubriqueDuMois::RuptureConventionnelleSoumise => const { CodeDeRubrique::du_moteur("indemnite_rupture_conventionnelle_soumise") },
            RubriqueDuMois::ActivitePartielle => const { CodeDeRubrique::du_moteur("activite_partielle") },
        }
    }
}

/// LES RUBRIQUES LIVREES, construites, sans celles d'aucune compagnie : ce que le logiciel sait d'une rubrique avant
/// toute configuration (la table de lecture des bulletins s'y rapporte).
pub fn livrees() -> R<Vec<Rubrique>> {
    livree()?.rangees.iter().cloned().map(|(c, v, place)| construire(c, v, OrigineDeRubrique::Base, place, None)).collect()
}

/// CE QUE `rubriques-base.json` DIT, tel que ses lecteurs le prennent : ses rubriques rangees (chacune avec sa place),
/// celles qui ne changent pas le contrat, et celles du spectacle.
struct Livree {
    rangees: Vec<(CodeDeRubrique, ChampsRubrique, Place)>,
    hors_du_contrat: Vec<RegleDeRubrique>,
    repetitions: Vec<RegleDeRubrique>,
    representations: Vec<RegleDeRubrique>,
}

/// LA SEULE LECTURE DE `rubriques-base.json` : une donnee livree, rangée dans le programme, lue une fois par processus
/// (`socle::forme::livree`) ; elle se tient (`les_rubriques_livrees_se_tiennent`).
fn livree() -> R<Arc<Livree>> {
    static CACHE: OnceLock<Arc<Livree>> = OnceLock::new();
    socle::forme::livree(&CACHE, RUBRIQUES_LIVREES, socle::du_logiciel!("Les rubriques livrées avec le logiciel (rubriques-base.json) ne se lisent pas."), |b: Base| {
        fn regles<T>(v: &[(CodeDeRubrique, T)]) -> Vec<RegleDeRubrique> {
            v.iter().map(|(c, _)| RegleDeRubrique(c.clone())).collect()
        }
        let hors_du_contrat = regles(&b.hors_du_contrat);
        let repetitions = regles(&b.repetitions);
        let representations = regles(&b.representations);
        let mut rangees = b.rangees()?;
        // Un cachet vaut les heures que l'annexe X lui donne ; aucune rubrique livree n'ecrit les siennes.
        for (code, cases, _) in &mut rangees {
            if cases.heures_forfait.is_some() {
                return Err(socle::echec::livree(&const { socle::fichiers::CheminRelatif::du_moteur("rubriques-base.json") }, code.as_str()));
            }
            if cases.unite == Some(Unite::Cachet) {
                cases.heures_forfait = Some(crate::allocation::allocation()?.cachet.heures);
            }
        }
        Ok(Livree { rangees, hors_du_contrat, repetitions, representations })
    })
}

/// `config/rubriques-compagnie.json` : les rubriques propres a la compagnie, chacune une fiche datee (`RubriqueDatee`) :
/// une rubrique livree qu'elle ajuste (son code est celui de la livree), une rubrique a elle, ou la copie d'une rubrique
/// (`RubriqueDatee::copie_de`). Elle se lit par `catalogues`, se reprend pour etre changee (`Catalogues::a_changer`) et
/// s'ecrit par la route qui la change (`routes::rubriques`).
#[derive(Deserialize, serde::Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct RubriquesDeLaCompagnie {
    #[serde(deserialize_with = "socle::forme::en_ordre", serialize_with = "socle::ecriture::en_ordre")]
    rubriques: Vec<(CodeDeRubrique, RubriqueDatee)>,
}

/// LES RUBRIQUES DE LA COMPAGNIE TELLES QUE LE GESTE LES A LUES (`catalogues`) : si sa feuille existe, ses rubriques
/// (aucune sans elle), et ses copies (`Regles`).
#[derive(PartialEq)]
struct Lues {
    existe: bool,
    rubriques: Vec<(CodeDeRubrique, RubriqueDatee)>,
    copies: Arc<Vec<(CodeDeRubrique, CodeDeRubrique)>>,
}

impl Lues {
    /// Les rubriques `ecrites` de la compagnie ; `None` : sa feuille n'existe pas.
    fn de(ecrites: Option<RubriquesDeLaCompagnie>) -> Lues {
        let existe = ecrites.is_some();
        let rubriques = match ecrites {
            Some(r) => r.rubriques,
            None => Vec::new(),
        };
        let copies = Arc::new(rubriques.iter().filter_map(|(c, d)| d.copie_de.clone().map(|o| (c.clone(), o))).collect());
        Lues { existe, rubriques, copies }
    }
}

/// Le nom de tout temps `libelle`, tel qu'une rubrique de la compagnie l'ecrit.
fn nom_de_tout_temps(libelle: &str) -> Vec<Datee<String>> {
    vec![Datee::dite(None, Some(libelle.trim().to_string()), None)]
}

impl RubriquesDeLaCompagnie {
    /// LE NOM `libelle` EST-IL LIBRE au catalogue `catalogue` de la compagnie, sans egard a la casse (`sauf` : la
    /// rubrique qu'on renomme) ? Sinon la liste d'une ligne montrerait deux fois le meme nom : le refus dit lequel est pris.
    fn nom_libre(catalogue: &[Rubrique], libelle: &str, sauf: Option<&CodeDeRubrique>) -> R<()> {
        let cherche = libelle.trim().to_lowercase();
        if cherche.is_empty() {
            return Err(socle::refus!("Le nom d'une rubrique ne peut pas être vide. Rien n'est écrit."));
        }
        match catalogue.iter().find(|r| Some(&r.code) != sauf && r.libelle.trim().to_lowercase() == cherche) {
            Some(pris) => Err(socle::refus!("Le nom « {} » est déjà celui d'une rubrique : choisissez-en un autre. Rien n'est écrit.", pris.libelle)),
            None => Ok(()),
        }
    }

    /// COPIER LA RUBRIQUE `copie_de` SOUS LE NOM `libelle` (Leandre, 02/12/2026 : « Copie de », « Nom ») : la copie se
    /// paie et se declare exactement comme l'originale, seul son nom change (`construire_catalogue` la construit de
    /// l'originale, son nom par-dessus) ; la copie d'une copie copie son originale. Elle prend le premier code libre
    /// `compagnie_<n>`, qu'elle rend. Une rubrique qui ne se saisit pas sur une carte (celle que le calcul d'un salarie
    /// au mois pose, une rubrique sortie des choix) ne se copie pas : sa copie ne se proposerait nulle part. `catalogue` :
    /// celui de la compagnie au jour de la copie.
    pub fn copier(&mut self, catalogue: &[Rubrique], copie_de: &CodeDeRubrique, libelle: &str) -> R<CodeDeRubrique> {
        let Some(originale) = catalogue.iter().find(|r| r.code == *copie_de).cloned() else {
            return Err(socle::refus!("La rubrique à copier n'est pas au catalogue : choisissez-la dans la liste. Rien n'est écrit."));
        };
        if !originale.se_copie() {
            return Err(socle::refus!("La rubrique « {} » ne se saisit pas sur une carte : elle ne se copie pas. Rien n'est écrit.", originale.libelle));
        }
        RubriquesDeLaCompagnie::nom_libre(catalogue, libelle, None)?;
        let pris: Vec<CodeDeRubrique> = catalogue.iter().map(|r| r.code.clone()).chain(self.rubriques.iter().map(|(c, _)| c.clone())).collect();
        let mut n = 1;
        let code = loop {
            let c = CodeDeRubrique::lire(&format!("compagnie_{}", n))?;
            if !pris.contains(&c) {
                break c;
            }
            n += 1;
        };
        let mut copie = RubriqueDatee::default();
        copie.libelle = Some(nom_de_tout_temps(libelle));
        copie.copie_de = Some(match originale.copie_de {
            Some(premiere) => premiere,
            None => originale.code,
        });
        self.rubriques.push((code.clone(), copie));
        Ok(code)
    }

    /// RENOMMER LA RUBRIQUE DE LA COMPAGNIE `code` (« une rubrique de la compagnie se renomme, et c'est tout ») : son nom
    /// de tout temps devient `libelle`. Une rubrique livree ne se renomme pas : elle se copie. `catalogue` : celui de la
    /// compagnie au jour du nom.
    pub fn renommer(&mut self, catalogue: &[Rubrique], code: &CodeDeRubrique, libelle: &str) -> R<()> {
        let livree = livrees()?.iter().any(|r| r.code == *code);
        let Some((_, d)) = self.rubriques.iter_mut().find(|(c, _)| c == code).filter(|_| !livree) else {
            return Err(socle::refus!("Seule une rubrique de la compagnie se renomme ; une rubrique livrée se copie, et sa copie se renomme. Rien n'est écrit."));
        };
        RubriquesDeLaCompagnie::nom_libre(catalogue, libelle, Some(code))?;
        d.libelle = Some(nom_de_tout_temps(libelle));
        Ok(())
    }
}

/// LA RUBRIQUE DU CALCUL, construite de ses cases (`ChampsRubrique`), sa seule construction : une case que la rubrique
/// doit dire, ou qui ne dit pas ce que sa forme attend, se refuse en la nommant.
fn construire(code: CodeDeRubrique, f: ChampsRubrique, origine: OrigineDeRubrique, place: Place, copie_de: Option<CodeDeRubrique>) -> R<Rubrique> {
    let faute = |cle: &str, quoi: &str| mal_decrite(&code, format!("Rubrique {} : `{}` {}.", repr(code.as_str()), cle, quoi));
    fn dite<T>(c: Option<T>, cle: &str, faute: &dyn Fn(&str, &str) -> socle::echec::Echec) -> R<T> {
        c.ok_or_else(|| faute(cle, "manque"))
    }
    let r = Rubrique {
        code: code.clone(),
        libelle: dite(f.libelle, "libelle", &faute)?,
        unite: dite(f.unite, "unite", &faute)?,
        nature: dite(f.nature, "nature", &faute)?,
        saisie: dite(f.saisie, "saisie", &faute)?,
        soumis: dite(f.soumis, "soumis", &faute)?,
        imposable: dite(f.imposable, "imposable", &faute)?,
        conges_spectacles: dite(f.conges_spectacles, "conges_spectacles", &faute)?,
        fondement: place.fondement,
        sens: dite(f.sens, "sens", &faute)?,
        // Dans sa forme la plus courte, une decimale au moins (`12.0`), comme une paie garde ses heures (`courte`).
        heures_forfait: f.heures_forfait.map(socle::grandeurs::courte),
        plafond: f.plafond,
        aem: f.aem,
        dsn_type: f.dsn_type,
        dsn_autres_bruts: f.dsn_autres_bruts,
        annexe: f.annexe,
        compte_pour: dite(f.compte_pour, "compte_pour", &faute)?,
        salaire_de_base: dite(f.salaire_de_base, "salaire_de_base", &faute)?,
        retabli: dite(f.retabli, "retabli", &faute)?,
        suspension: dite(f.suspension, "suspension", &faute)?,
        arret_de_travail: dite(f.arret_de_travail, "arret_de_travail", &faute)?,
        conges_pris: dite(f.conges_pris, "conges_pris", &faute)?,
        dsn_bloc52: f.dsn_bloc52,
        piece: place.piece,
        heures_deja_comptees: place.heures_deja_comptees,
        part_perdue_aux_conges: place.part_perdue_aux_conges,
        rupture_d_un_cdi: place.rupture_d_un_cdi,
        prime_annuelle: place.prime_annuelle,
        origine,
        dit: f.dit,
        hors_des_choix: f.hors_des_choix == Some(true),
        copie_de,
    };
    r.verifier()?;
    Ok(r)
}

/// Le fichier des rubriques propres a la compagnie, sous la compagnie.
pub const RUBRIQUES_COMPAGNIE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/rubriques-compagnie.json");

/// LE CATALOGUE D'UNE COMPAGNIE A CHAQUE EPOQUE, de ses feuilles lues une fois par geste (`catalogues`, sa seule porte) :
/// il ne change qu'aux jours ou une valeur datee de ses rubriques commence (`fiche::valeur_au`). Chaque epoque se
/// construit la premiere fois qu'un jour d'elle est demande, et garde son catalogue ou son refus pour le geste. L'epoque 0
/// vaut jusqu'au premier de ces jours (`debuts`), l'epoque `i` a partir du `i`-ieme. Le calcul d'un mois le recoit du `Contexte` (`LuDeLaCompagnie::catalogues`).
///
/// Le catalogue des rubriques d'une compagnie, toutes ses époques : `Catalogues::au`, `Catalogues::rubrique`,
/// `Catalogues::rubrique_a_saisir`) : construit une fois par geste par `mur::catalogues`, lu par le mur avec le reste
/// du dossier (`LuDeLaCompagnie::catalogues`) ; le stock des engagements est tiré avec lui (`Stock::du_dossier`), et la
/// vue d'un engagement le reçoit (`Objet::vue`) ; sans compagnie, par ce que `mur::catalogues` nomme (ce qui se lit
/// depuis l'installation, l'atelier.
pub struct Catalogues {
    racine: PathBuf,
    lues: Arc<Lues>,
    livree: Arc<Livree>,
    debuts: Vec<Jour>,
    epoques: Vec<OnceLock<R<Arc<Vec<Rubrique>>>>>,
    /// La cle de l'ordre alphabetique de chaque rubrique de chaque epoque (`alphabetique_au`).
    alphabetiques: Vec<OnceLock<R<Arc<std::collections::HashMap<CodeDeRubrique, String>>>>>,
}

impl std::fmt::Debug for Catalogues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Catalogues").field("debuts", &self.debuts).finish_non_exhaustive()
    }
}

impl Catalogues {
    /// LE CATALOGUE DES RUBRIQUES `ecrites` DE LA COMPAGNIE sous `racine` (`None` : elle n'en a pas ecrit), sur les
    /// rubriques livrees : ses epoques, aucune encore construite. Il ne lit rien.
    pub fn de(racine: &Path, ecrites: Option<RubriquesDeLaCompagnie>) -> R<Catalogues> {
        let lues = Lues::de(ecrites);
        struct Debuts(Vec<Jour>);
        impl VoirListe for Debuts {
            fn liste<T: socle::ecriture::EcritureDeCase>(&mut self, _: crate::fiche::CaseDeFiche, liste: &[Datee<T>]) {
                self.0.extend(liste.iter().filter_map(|e| e.depuis));
            }
        }
        let mut debuts = Debuts(Vec::new());
        for (_, r) in &lues.rubriques {
            r.voir_listes(&mut debuts);
        }
        let mut debuts = debuts.0;
        debuts.sort();
        debuts.dedup();
        let epoques = (0..=debuts.len()).map(|_| OnceLock::new()).collect();
        let alphabetiques = (0..=debuts.len()).map(|_| OnceLock::new()).collect();
        Ok(Catalogues { racine: racine.to_path_buf(), lues: Arc::new(lues), livree: livree()?, debuts, epoques, alphabetiques })
    }

    /// CE CATALOGUE DIT-IL LES MEMES RUBRIQUES QUE `autre` ? La meme compagnie, et les memes rubriques ecrites : les
    /// rubriques livrees sont celles du programme. Il ne lit rien.
    pub fn dit_les_memes(&self, autre: &Catalogues) -> bool {
        self.racine == autre.racine && (Arc::ptr_eq(&self.lues, &autre.lues) || self.lues == autre.lues)
    }

    /// Le catalogue de l'epoque de `jour`, construit a un jour de cette epoque (`jour` lui-meme pour la premiere, son
    /// premier jour pour les autres : le catalogue est le meme a tous ses jours).
    pub fn au(&self, jour: &Jour) -> R<Arc<Vec<Rubrique>>> {
        let (i, construit_a) = match self.debuts.iter().rposition(|d| d <= jour) {
            Some(k) => (k + 1, self.debuts[k]),
            None => (0, *jour),
        };
        self.epoques[i].get_or_init(|| construire_catalogue(&self.livree.rangees, &self.lues, &construit_a).map(Arc::new)).clone()
    }

    /// LA CLE DE L'ORDRE ALPHABETIQUE de chaque rubrique du catalogue de l'epoque de `jour` (`au`), par son code : son
    /// libelle tel qu'une recherche le compare (`socle::texte::cle_recherche`), prise une fois par epoque.
    pub fn alphabetique_au(&self, jour: &Jour) -> R<Arc<std::collections::HashMap<CodeDeRubrique, String>>> {
        // Avant le premier changement de catalogue, la premiere epoque (comme `au`).
        let i = match self.debuts.iter().rposition(|d| d <= jour) {
            Some(k) => k + 1,
            None => 0,
        };
        self.alphabetiques[i]
            .get_or_init(|| Ok(Arc::new(self.au(jour)?.iter().map(|r| (r.code.clone(), socle::texte::cle_recherche(&r.libelle))).collect())))
            .clone()
    }

    /// Les regles de ses rubriques : les copies de la meme lecture que ses epoques.
    pub fn regles(&self) -> Regles {
        Regles(self.lues.copies.clone())
    }

    /// LES RUBRIQUES QUE LA COMPAGNIE A ECRITES, telles que le geste les a lues, A CHANGER par la route qui les ecrit
    /// (`routes::rubriques`) : une ecriture est une marche, aucune autre ne les a changees depuis.
    pub fn a_changer(&self) -> RubriquesDeLaCompagnie {
        RubriquesDeLaCompagnie { rubriques: self.lues.rubriques.clone() }
    }

    /// LA RUBRIQUE DU CODE `code`, telle qu'elle vaut a `jour` ; `None` : le catalogue ne l'a pas. Un catalogue qui ne se
    /// construit pas refuse. La seule recherche d'une rubrique par son code.
    pub fn rubrique_du_code(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Option<Rubrique>> {
        Ok(self.au(jour)?.iter().find(|r| r.code == *code).cloned())
    }

    /// Une rubrique par son code, telle qu'elle vaut a `jour`. Refuse un code inconnu : mieux vaut s'arreter que payer une
    /// ligne dont on ignore le regime.
    pub fn rubrique(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Rubrique> {
        let cat = self.au(jour)?;
        if let Some(r) = cat.iter().find(|r| r.code == *code) {
            return Ok(r.clone());
        }
        let mut connues: Vec<&str> = cat.iter().map(|r| r.code.as_str()).collect();
        connues.sort();
        Err(socle::refus!("Rubrique inconnue : {}. Connues : {}.", repr(code.as_str()), connues.join(", ")))
    }

    /// UNE RUBRIQUE QU'UNE CARTE SAISIT, telle qu'elle vaut a `jour` : celle de la piece d'un salarie au mois ne se
    /// saisit pas, le calcul qui tient sa cle la compose (`RubriqueDuMois`).
    pub fn rubrique_a_saisir(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Rubrique> {
        let r = self.rubrique(code, jour)?;
        if r.piece.is_some() {
            return Err(socle::refus!(
                "La rubrique {} ne se saisit pas : le calcul d'un contrat payé au mois la pose lui-même.",
                repr(code.as_str())
            ));
        }
        Ok(r)
    }
}

/// LE CATALOGUE A `jour` : les rubriques livrees, chacune sous les cases que la compagnie en dit a cette date, puis les
/// siennes (`config/rubriques-compagnie.json`, datees comme toute la configuration : une rubrique changee a une date ne
/// change pas les paies d'avant ; une rubrique qui ne dit encore rien a `jour` n'existe pas).
fn construire_catalogue(base: &[(CodeDeRubrique, ChampsRubrique, Place)], lues: &Lues, jour: &Jour) -> R<Vec<Rubrique>> {
    // code -> (cases, place, propre a la compagnie) ; une rubrique de la compagnie n'a pas de place (ni piece, ni heures
    // deja comptees), et celle qu'elle ajuste garde la sienne.
    // Une copie (`copie_de`) se construit apres les autres : de son originale telle que la compagnie l'ajuste a `jour`,
    // ses propres cases (son nom) par-dessus, et la place de l'originale.
    let mut brut: Vec<(CodeDeRubrique, ChampsRubrique, Place, bool, Option<CodeDeRubrique>)> = base.iter().cloned().map(|(c, v, p)| (c, v, p, false, None)).collect();
    let mut copies = Vec::new();
    for (c, datee) in &lues.rubriques {
        let v = datee.au(jour);
        if v.est_vide() {
            continue;
        }
        if let Some(o) = &datee.copie_de {
            copies.push((c.clone(), v, o.clone()));
            continue;
        }
        match brut.iter_mut().find(|e| e.0 == *c) {
            Some(e) => e.1.par_dessus(&v),
            None => brut.push((c.clone(), v, Place::default(), true, None)),
        }
    }
    for (c, v, o) in copies {
        let Some((_, cases, place, _, _)) = brut.iter().find(|e| e.0 == o && e.4.is_none()).cloned() else {
            return Err(mal_decrite(&c, format!("Rubrique {} : `copie_de` nomme {}, qui n'est pas au catalogue.", repr(c.as_str()), repr(o.as_str()))));
        };
        let mut cases = cases;
        cases.par_dessus(&v);
        brut.push((c, cases, place, true, Some(o)));
    }
    let mut out = Vec::new();
    for (code, d, place, propre, copie_de) in brut {
        out.push(construire(code, d, if propre { OrigineDeRubrique::Compagnie } else { OrigineDeRubrique::Base }, place, copie_de)?);
    }
    out.sort_by_key(|r| r.libelle.to_lowercase());
    Ok(out)
}

/// Le code S21.G00.54.001 de cette ligne de paie, ou `None` : `genre` de la saisie dit lequel des cinq avantages en
/// nature. Une ligne d'avantage en nature sans genre se refuse en se nommant : la rubrique ne le dit pas a sa place.
/// Seul le calcul d'une ligne de paie l'appelle (`engagement::calcul::ligne_brut`) ; une paie ecrite garde le code
/// qu'il a rendu et se relit sans lui.
pub fn code_54(r: &Rubrique, genre: Option<AutreElementDeRevenuBrut>) -> R<Option<AutreElementDeRevenuBrut>> {
    let Some(code) = r.dsn_autres_bruts else { return Ok(None) };
    let Some(genre) = genre else {
        if code.avantage_en_nature() {
            return Err(socle::echec::a_la_cle(&format!("La ligne « {} » ne dit pas le genre de l'avantage en nature : le choisir dans la liste.", r.libelle), "genre", String::new()));
        }
        return Ok(Some(code));
    };
    if !code.avantage_en_nature() {
        return Err(socle::echec::a_la_cle(&format!("La ligne « {} » dit le genre d'un avantage en nature, et ce n'en est pas un : retirer ce genre.", r.libelle), "genre", repr_texte(genre.code())));
    }
    if genre.avantage_en_nature() {
        return Ok(Some(genre));
    }
    let avantages: Vec<AutreElementDeRevenuBrut> = AutreElementDeRevenuBrut::TOUS.iter().copied().filter(|a| a.avantage_en_nature()).collect();
    Err(socle::echec::a_la_cle(
        &format!("La ligne « {} » porte un genre d'avantage en nature inconnu : le choisir dans la liste.", r.libelle),
        "genre",
        format!("{} ; connus : {}", repr_texte(genre.code()), avantages.iter().map(|a| a.code()).collect::<Vec<_>>().join(", ")),
    ))
}
