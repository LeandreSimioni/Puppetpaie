//! Les metiers du spectacle et la fiche telle qu'elle vaut pour un engagement (`emploi_de`, `emploi_du_mois`).
//!
//! Deux fichiers livres avec le code, chacun lu par sa forme, une fois tant qu'il ne change pas : `emplois-base.json`
//! (le catalogue, `BaseEmplois`) et `nomenclature-emplois-ft.json` (les codes France Travail, `Nomenclature`). Un
//! metier se lit par `metier`, qui rend un `Metier` : celui du catalogue, sinon celui de la nomenclature.
//!
//! De l'interface (l'accueil, `routes::ouverture`) : `catalogue`, `familles`,
//! `noms_des_conventions` et `controler_fiche`.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use socle::fichiers::{repr, CheminRelatif};

/// Le catalogue livre des emplois, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("emplois-base.json");

/// La nomenclature des emplois de France Travail, livree sous `donnees/`.
const NOMENCLATURE: CheminRelatif = CheminRelatif::du_moteur("nomenclature-emplois-ft.json");
use socle::echec::R;
use socle::date::{Jour, Periode};

use crate::contexte::{Contexte, IdSalarie};
use crate::fiche::{CaseDeFiche, CaseSalarie, CodeEmploiFt, CodePcsEse, FicheSalarie, Idcc, Lue, Statut, StatutCategorielRc, StatutConventionnel};
use crate::minima::CleDeGrille;

socle::donnee_livree! {
    /// `emplois-base.json` : le catalogue des metiers, dans l'ordre ou le deroulant les montre, et les noms courts des
    /// conventions. Sa `note` dit le perimetre, les sources et les regles de chaque champ.
    #[derive(Debug, Clone, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct BaseEmplois {
        pub quoi: String,
        pub note: String,
        /// IDCC -> le nom court de la convention.
        pub conventions: BTreeMap<Idcc, String>,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        pub emplois: Vec<(CodeEmploi, FicheDuCatalogue)>,
        pub avenant_aux_listes: AvenantAuxListes,
        /// La PCS-ESE (S21.G00.40.004) d'un metier dont l'engagement dit le niveau, par la categorie que la convention du
        /// contrat donne a ce niveau (`Metier::categorie_du_niveau_dit`), ou d'un metier que la convention du contrat classe
        /// autrement que le catalogue par defaut (`Metier::categorie_selon_la_convention`) : celle que les fiches Insee donnent a cette
        /// categorie du personnel technique des spectacles (`resoudre`), a la place de la PCS du catalogue que l'entree
        /// remplace (`PcsDUneCategorie::remplace`). Une categorie absente, ou une autre PCS, garde la PCS du catalogue.
        pub pcs_par_categorie: BTreeMap<crate::fiche::CategorieConventionnelle, PcsDUneCategorie>,
    }
}

socle::donnee_livree! {
    /// LA PCS-ESE QUE LES FICHES INSEE DONNENT A UNE CATEGORIE DE LA CONVENTION (`BaseEmplois::pcs_par_categorie`), les
    /// PCS-ESE du catalogue (rubriques du personnel technique des spectacles) qu'elle remplace, et ce qui la fonde.
    #[derive(Debug, Clone, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct PcsDUneCategorie {
        pub pcs_ese: CodePcsEse,
        pub remplace: Vec<CodePcsEse>,
        pub source: crate::source::Fondement,
    }
}

/// L'ANNEXE DU REGLEMENT D'ASSURANCE CHOMAGE dont releve un intermittent : la VIII (les ouvriers et techniciens), la X
/// (les artistes) (`atelier/reference/sources/plafond-intermittents/unedic-annexe8-convention-20241115.txt`,
/// `…annexe10…`, art. 1er). Une liste du texte ; trois ecritures, dites par la forme qui la porte : son nom (`X`,
/// `VIII` : une rubrique de `rubriques-base.json`, une source), son numero (`8`, `10` : `emplois-base.json`, la
/// nomenclature de France Travail, ce que la page lit d'un metier : `en_nombre`).
///
/// Annexe du règlement d'assurance chômage : celle d'un métier ; aucune pour un emploi permanent du spectacle,
/// `FicheDuCatalogue::annexe` vide, `Metier::emploi_permanent` ; l'annexe VIII (les ouvriers et techniciens) ou X (les
/// artistes) dont relève un intermittent. `Viii`, `X` ; écrite par son nom (`X`, `VIII` : l'annexe d'une rubrique,
/// celle d'une source) ou par son numéro (`8`, `10` : `emplois-base.json`, la nomenclature, un métier rendu,
/// `emplois::annexe_en_nombre`). Que portent un métier (`Metier::annexe`), la rubrique, une source citée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnnexeChomage {
    #[serde(rename = "VIII")]
    Viii,
    #[serde(rename = "X")]
    X,
}

impl AnnexeChomage {
    /// Son nom, tel qu'une rubrique ou une source le porte : `X`, `VIII`.
    pub fn nom(self) -> &'static str {
        match self {
            AnnexeChomage::Viii => "VIII",
            AnnexeChomage::X => "X",
        }
    }

    /// Son numero, tel que le catalogue des metiers et la nomenclature l'ecrivent : 8, 10.
    pub fn numero(self) -> u8 {
        match self {
            AnnexeChomage::Viii => 8,
            AnnexeChomage::X => 10,
        }
    }

    /// L'annexe de numero `n`, s'il en est un.
    fn du_numero(n: u8) -> Option<AnnexeChomage> {
        match n {
            8 => Some(AnnexeChomage::Viii),
            10 => Some(AnnexeChomage::X),
            _ => None,
        }
    }
}

/// L'ANNEXE ECRITE PAR SON NUMERO (`#[serde(with = "droit::emplois::annexe_en_nombre")]`) : `emplois-base.json`, la
/// nomenclature, un metier rendu ; `option` pour un `Option<AnnexeChomage>`. Un autre numero se refuse a la lecture.
pub mod annexe_en_nombre {
    use super::AnnexeChomage;

    pub fn serialize<S: serde::Serializer>(a: &AnnexeChomage, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(a.numero())
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AnnexeChomage, D::Error> {
        lue(<u8 as serde::Deserialize>::deserialize(d)?)
    }

    /// L'annexe de numero `n` ; un autre numero se refuse en le nommant.
    fn lue<E: serde::de::Error>(n: u8) -> Result<AnnexeChomage, E> {
        match AnnexeChomage::du_numero(n) {
            Some(a) => Ok(a),
            None => Err(E::custom(format!("annexe {} inconnue : l'assurance chômage n'en a que deux, la 8 (technicien) et la 10 (artiste)", n))),
        }
    }

    pub mod option {
        use super::AnnexeChomage;

        pub fn serialize<S: serde::Serializer>(a: &Option<AnnexeChomage>, s: S) -> Result<S::Ok, S::Error> {
            match a {
                Some(a) => s.serialize_some(&a.numero()),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<AnnexeChomage>, D::Error> {
            match <Option<u8> as serde::Deserialize>::deserialize(d)? {
                Some(n) => super::lue(n).map(Some),
                None => Ok(None),
            }
        }
    }
}

/// LE CODE D'UN METIER DU SPECTACLE : un code de la nomenclature des emplois du spectacle
/// (`nomenclature-emplois-ft.json`, relevee de la table ART de la DSN,
/// `atelier/reference/sources/dsn-nomenclatures/table-ART-20260924.txt`, par `moteur-atelier extraire emplois` :
/// `logiciel/donnees/sources.json`, `net-entreprises-table-art`). Chaque
/// metier du catalogue (`emplois-base.json`) a le sien, et un metier hors catalogue se choisit dans la nomenclature
/// (sa `note`) : le metier qu'une carte choisit, la cle du catalogue, celui d'un deroulant. Un metier que la compagnie a
/// cree (Configuration › Métiers, `MetierCree`) a le sien, `CIE-` et son numero : il ne s'ecrit jamais comme un code de
/// la nomenclature (ses codes n'ont que des lettres et des chiffres), et ne masque donc aucun metier du catalogue. Un
/// metier du catalogue que la nomenclature ne nomme pas (une fonction de la grille d'une convention sans code France
/// Travail : l'accordeur) a le sien, `CAT-` et un nom en capitales (`CodeEmploi::propre_au_catalogue`), et declare le
/// code voisin que le catalogue choisit (`FicheDuCatalogue::code_declare`). Hors de ces trois formes, un code se refuse.
/// Saisi, il se range sans ses blancs de bord et en capitales.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct CodeEmploi(String);

impl socle::valeur_de_texte::Designation for CodeEmploi {}

/// Le debut du code d'un metier que la compagnie a cree (`CodeEmploi::cree`).
const PREFIXE_CREE: &str = "CIE-";

/// Le debut du code d'un metier du catalogue que la nomenclature ne nomme pas (`CodeEmploi::propre_au_catalogue`).
const PREFIXE_DU_CATALOGUE: &str = "CAT-";

impl CodeEmploi {
    /// Le code `texte`, s'il est de la nomenclature, celui d'un metier cree (`CIE-` et son numero) ou un code propre au
    /// catalogue (`CAT-` et son nom).
    pub fn lire(texte: &str) -> R<CodeEmploi> {
        match CodeEmploi::du_texte(texte)? {
            Some(c) => Ok(c),
            None => Err(socle::refus!("Métier {} inconnu : ni dans le catalogue des emplois, ni dans la nomenclature de France Travail.", repr(texte))),
        }
    }

    /// Le code `texte`, s'il est de la nomenclature, celui d'un metier cree ou un code propre au catalogue ; `None` sinon
    /// (une frappe en cours, un code qu'aucune liste n'a). Une lecture, qui n'a rien a refuser d'un code inconnu, le lit
    /// ici.
    pub fn du_texte(texte: &str) -> R<Option<CodeEmploi>> {
        if CodeEmploi::numero_de(texte).is_some() || CodeEmploi::nom_propre_de(texte).is_some() {
            return Ok(Some(CodeEmploi(texte.to_string())));
        }
        CodeEmploi::de_la_nomenclature(texte)
    }

    /// Le nom d'un code propre au catalogue (`CAT-` et des capitales, des chiffres ou des tirets, sans tiret au bord), ou
    /// `None`. Il porte un tiret : il ne s'ecrit jamais comme un code de la nomenclature, et son debut n'est pas celui
    /// d'un metier cree.
    fn nom_propre_de(texte: &str) -> Option<&str> {
        let n = texte.strip_prefix(PREFIXE_DU_CATALOGUE)?;
        let bon = !n.is_empty() && !n.starts_with('-') && !n.ends_with('-') && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
        bon.then_some(n)
    }

    /// Est-il le code propre d'un metier du catalogue que la nomenclature ne nomme pas (`CAT-` et son nom) ?
    pub fn propre_au_catalogue(&self) -> bool {
        CodeEmploi::nom_propre_de(&self.0).is_some()
    }

    /// A-t-il un code qui lui est propre, hors de la nomenclature (un metier cree, `CIE-` ; un code propre au catalogue,
    /// `CAT-`) ? Une fiche de salarie ne l'ecrit pas : son code emploi (S21.G00.40.005) est de la nomenclature.
    pub fn hors_de_la_nomenclature(&self) -> bool {
        self.numero_cree().is_some() || self.propre_au_catalogue()
    }

    /// Le code du metier cree de numero `numero` : `CIE-1`, `CIE-2`...
    pub fn cree(numero: u32) -> CodeEmploi {
        CodeEmploi(format!("{}{}", PREFIXE_CREE, numero))
    }

    /// Le numero d'un code de metier cree (`CIE-` et un entier sans zero de tete), ou `None`.
    fn numero_de(texte: &str) -> Option<u32> {
        let n = texte.strip_prefix(PREFIXE_CREE)?;
        if n.starts_with('0') || !n.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        n.parse::<u32>().ok()
    }

    /// Le numero du metier, s'il est un metier que la compagnie a cree.
    pub fn numero_cree(&self) -> Option<u32> {
        CodeEmploi::numero_de(&self.0)
    }

    /// Le code `texte`, s'il est de la nomenclature ; `None` sinon.
    fn de_la_nomenclature(texte: &str) -> R<Option<CodeEmploi>> {
        let code = CodeEmploi(texte.to_string());
        Ok(nomenclature()?.emplois.contains_key(&code).then_some(code))
    }

    /// LE METIER QUE NOMME UN CODE EMPLOI DECLARE (S21.G00.40.005, `CodeEmploiFt`) : celui de la nomenclature de meme
    /// code, quand il y est (un code de la table ART) ; `None` pour un code qui n'en nomme aucun (« 999SPT », un autre
    /// code de la norme).
    pub fn du_code_declare(c: &crate::fiche::CodeEmploiFt) -> R<Option<CodeEmploi>> {
        CodeEmploi::de_la_nomenclature(c.as_str())
    }

    /// LE CODE EMPLOI DECLARE `c`, s'il se declare encore le `jour` : un code que la table ART a ferme avant ce jour
    /// (`EmploiFt::ferme_avant`) ne se declare plus (CCH-18), d'ou qu'il vienne (le metier, la fiche du salarie, la carte).
    pub fn declarable_le(c: &crate::fiche::CodeEmploiFt, jour: Jour) -> R<()> {
        let nomenclature = nomenclature()?;
        match nomenclature.emplois.get(&CodeEmploi(c.as_str().to_string())).and_then(|e| e.ferme_avant(jour)) {
            Some(fin) => Err(socle::refus!(
                "Le code emploi {} est fermé depuis le {} dans la nomenclature des emplois du spectacle (DSN, S21.G00.40.005) : choisir un code ouvert pour le métier de l'engagement.",
                c.as_str(),
                fin.jj_mm_aaaa()
            )),
            None => Ok(()),
        }
    }

    /// Le texte saisi `texte` dans sa forme, avant d'etre lu : sans ses blancs de bord, en capitales.
    pub fn rangee(texte: &str) -> String {
        socle::texte::en_capitales(texte)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// SON METIER, le seul chemin : celui que la compagnie a cree (ses metiers crees, que `lu` porte), sinon celui du
    /// catalogue, avec le code Insee que la compagnie lui a donne (`LuDeLaCompagnie::code_insee`), sinon celui de la nomenclature, qui a tous les codes. Un metier cree qui n'est pas dans les metiers de
    /// la compagnie se refuse en disant ou le creer ; des metiers crees qui ne se lisent pas ne refusent qu'un code cree.
    /// Celui qu'un engagement a choisi se lit par `metier_tel_que_choisi`, qui passe par ici quand il ne porte pas sa
    /// ligne.
    pub fn metier(&self, lu: &crate::contexte::LuDeLaCompagnie) -> R<Metier> {
        if self.numero_cree().is_none() {
            let mut m = self.du_catalogue_ou_de_la_nomenclature()?;
            if let (FicheDuMetier::Catalogue(f), Some(pcs)) = (&mut m.fiche, lu.code_insee(self)) {
                f.dire_la_pcs(pcs.clone());
            }
            return Ok(m);
        }
        let Some(m) = lu.metiers_crees()?.iter().find(|m| m.code == *self) else {
            return Err(crate::fiche::CaseARemplir::page(crate::page::PageDeLaConfiguration::Metiers)
                .refus(socle::echec::Classe::Manque, socle::mots!("Le métier {} n'est pas dans les métiers de la compagnie : créez-le d'abord.", self)));
        };
        Ok(m.metier())
    }

    /// LE METIER QU'UN ENGAGEMENT A CHOISI SOUS CE CODE (Leandre, 01/12/2026 : « le métier appartient à l'engagement ») :
    /// `choisie`, la ligne du metier cree telle que sa carte l'a choisie (`engagement::stock::Saisie::metiers_crees`),
    /// quand elle est celle de ce code ; sinon ce que le code nomme aujourd'hui (`metier`) : un metier du catalogue ou de
    /// la nomenclature, ou un metier cree qu'aucune ligne choisie ne porte encore (une carte ecrite avant qu'elle
    /// s'ecrive, une carte qui vient de le choisir).
    pub fn metier_tel_que_choisi(&self, choisie: Option<&MetierCree>, lu: &crate::contexte::LuDeLaCompagnie) -> R<Metier> {
        match choisie.filter(|m| m.code == *self) {
            Some(m) => Ok(m.metier()),
            None => self.metier(lu),
        }
    }

    /// Le metier d'un code de la nomenclature ou propre au catalogue : celui du catalogue, sinon celui de la nomenclature.
    /// Il ne lit rien de la compagnie : un code qu'elle a cree se lit par `metier`, et se refuse ici comme la-bas quand
    /// on ne le lui donne pas.
    pub fn du_catalogue_ou_de_la_nomenclature(&self) -> R<Metier> {
        if self.numero_cree().is_some() {
            return Err(crate::fiche::CaseARemplir::page(crate::page::PageDeLaConfiguration::Metiers)
                .refus(socle::echec::Classe::Manque, socle::mots!("Le métier {} n'est pas dans les métiers de la compagnie : créez-le d'abord.", self)));
        }
        if let Some((_, f)) = base()?.emplois.iter().find(|(c, _)| c == self) {
            return Ok(Metier::du_catalogue(self, f));
        }
        if self.propre_au_catalogue() {
            return Err(socle::refus!("Le métier {} n'est plus dans le catalogue des métiers livré avec le logiciel : en choisir un autre.", self));
        }
        let n = nomenclature()?.emplois.get(self).cloned().ok_or_else(|| socle::echec::livree(&NOMENCLATURE, &self.0))?;
        Ok(Metier { code: self.clone(), code_declare: Some(self.clone()), fiche: FicheDuMetier::Nomenclature(n) })
    }
}

impl std::fmt::Display for CodeEmploi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for CodeEmploi {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        CodeEmploi::lire(&socle::forme::range_si_saisi(String::deserialize(d)?, CodeEmploi::rangee)).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

socle::noms_fermes! {
    /// LA FAMILLE D'UN METIER DU CATALOGUE (`emplois-base.json`), qui groupe le deroulant.
    //
    // Famille d'un métier : le groupe d'un métier du catalogue (« Artistes », « Son »…), qui ordonne le déroulant
    // (`emplois::familles` : les artistes en tête) ; une liste du logiciel (`socle::noms_fermes!`), écrite par son nom
    // dans `emplois-base.json` et `familles_costume` des clauses ; un métier hors du catalogue n'en a pas
    // (`Metier::famille`). Que portent un métier du catalogue et celui d'un déroulant, ce que rendent
    // `metiers-catalogue` et la page de configuration ; « Artistes » et « Cirque et rue » disent l'artiste-interprète
    // de la 1734.
    FamilleDeMetier, "Famille de métier" {
        AccueilEtBilletterie = "Accueil et billetterie",
        Artistes = "Artistes",
        AudiovisuelDansLeSpectacle = "Audiovisuel dans le spectacle",
        CirqueEtRue = "Cirque et rue",
        CostumeCoiffureMaquillage = "Costume, coiffure, maquillage",
        CreationEtEvenement = "Création et événement",
        DecorEtConstruction = "Décor et construction",
        EditionPhonographique = "Édition phonographique",
        FilmsDAnimation = "Films d'animation",
        Lumiere = "Lumière",
        MiseEnSceneEtCreation = "Mise en scène et création",
        Musique = "Musique",
        ProductionAudiovisuelle = "Production audiovisuelle",
        ProductionCinematographique = "Production cinématographique",
        ProductionEtAdministration = "Production et administration",
        Radiodiffusion = "Radiodiffusion",
        RegieEtPlateau = "Régie et plateau",
        Son = "Son",
        TechniquesDuSpectacle = "Techniques du spectacle",
        Telediffusion = "Télédiffusion",
    }
}

/// QUAND LA LISTE DE L'ANNEXE 8 D'UNE CONVENTION NOMME UN METIER qu'elle n'a pas nomme a toute date : l'avenant n° 3 du
/// 8 octobre 2026 remplace les listes 2, 4 et 9 (3097, 3252, 3241) et « entre en vigueur au lendemain de la publication de
/// son arrêté d'agrément » (art. 2), le 7 decembre 2026 (`arrete-2026-annexe-viii-avenant-3/`). Elle vaut
/// alors pour tous les contrats, ceux en cours compris (arrete du 4 decembre 2026, art. 1er).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SurLaListe {
    /// L'avenant l'y fait entrer.
    Entre,
    /// L'avenant l'en fait sortir.
    Sort,
}

/// Une fiche figee et un metier cree d'une compagnie (`FicheDuCatalogue`) portent aussi l'ancienne forme, un jour :
/// `{"depuis": …}`, il entre, `{"jusqu_au": …}`, il sort. Le jour se lit et ne dit rien : l'avenant le dit
/// (`AvenantAuxListes`), et l'enregistrement suivant ecrit le mot.
impl<'de> Deserialize<'de> for SurLaListe {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<SurLaListe, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Mot {
            Entre,
            Sort,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct UnJour {
            depuis: Option<Jour>,
            jusqu_au: Option<Jour>,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Ecrite {
            Mot(Mot),
            UnJour(UnJour),
        }
        match Ecrite::deserialize(d)? {
            Ecrite::Mot(Mot::Entre) | Ecrite::UnJour(UnJour { depuis: Some(_), jusqu_au: None }) => Ok(SurLaListe::Entre),
            Ecrite::Mot(Mot::Sort) | Ecrite::UnJour(UnJour { depuis: None, jusqu_au: Some(_) }) => Ok(SurLaListe::Sort),
            Ecrite::UnJour(_) => Err(serde::de::Error::custom("un métier entre dans la liste, ou il en sort")),
        }
    }
}

socle::designations!(SurLaListe, AnnexeChomage);

crate::source::regle! {
    /// LES LISTES 2, 4 ET 9 DE L'ANNEXE 8 QUE L'AVENANT N° 3 REMPLACE : en vigueur au lendemain du jour ou son arrete d'agrement
    /// est `publie`.
    pub struct AvenantAuxListes {
        pub publie: Jour,
    }
}

impl SurLaListe {
    /// La liste en vigueur le `jour` nomme-t-elle le metier ?
    fn nomme(self, jour: &Jour) -> R<bool> {
        let neuve = *jour > base()?.avenant_aux_listes.publie;
        Ok(match self {
            SurLaListe::Entre => neuve,
            SurLaListe::Sort => !neuve,
        })
    }
}

socle::donnee_livree! {
    /// Un metier du catalogue : ce que les declarations demandent (le libelle et sa forme declaree S21.G00.40.006, la
    /// PCS-ESE 40.004, le statut artiste ou technicien, le statut conventionnel 40.002, cadre par defaut 40.003), sa famille,
    /// les conventions dont le deroulant le montre, et la ligne de minima et de classification de chaque convention qui
    /// le nomme (la `note` de `emplois-base.json`). Sa forme s'ecrit dans les fichiers des compagnies : celle d'un metier
    /// cree (`config/metiers-crees.json`, `MetierCree::fiche`, et la meme ligne telle qu'un engagement l'a choisie dans son
    /// fichier, `engagement::stock::Saisie::metiers_crees`) et, entiere, dans la fiche figee de chaque paie
    /// (`MetierFige`, `paies/AAAA-MM.json`) : une cle qu'on y exigerait ou qu'on y retirerait se lit encore dans
    /// l'ancienne forme.
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct FicheDuCatalogue {
        pub libelle: String,
        pub feminin: String,
        pub pcs_ese: CodePcsEse,
        pub statut: Statut,
        pub famille: FamilleDeMetier,
        pub cadre_par_defaut: bool,
        /// Le defaut cadre d'une convention qui le dit autrement (le dramaturge, cadre dans la 1285).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub cadre_selon_la_convention: Option<BTreeMap<Idcc, bool>>,
        pub statut_conventionnel: StatutConventionnel,
        /// Le statut conventionnel non cadre (S21.G00.40.002) d'une convention dont la regle le dit autrement
        /// (`statut_conventionnel` dans la `note` de `emplois-base.json` : celui de sa grille), comme `cadre_selon_la_convention`.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub statut_selon_la_convention: Option<BTreeMap<Idcc, StatutConventionnel>>,
        /// La PCS-ESE d'une convention qui le classe dans une categorie dont la fiche Insee de `pcs_ese` ne veut pas, et que
        /// la table par categorie (`BaseEmplois::pcs_par_categorie`, le personnel technique du spectacle) ne remplace pas :
        /// celle que la fiche Insee donne a ce statut (le responsable presse et communication, cadre dans la 1285 : 375b).
        /// La `note` du metier dit la fiche. Lue par `Metier::pcs_ese_dans`, seule.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub pcs_selon_la_convention: Option<BTreeMap<Idcc, CodePcsEse>>,
        /// `true` : la compagnie a dit elle-meme sa PCS-ESE (`dire_la_pcs`) ; elle se declare telle quelle, dans toute
        /// convention et a tout niveau. Le catalogue livre ne le porte pas.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub pcs_de_la_compagnie: Option<bool>,
        /// `false` : un texte range ce metier hors du personnel technique (un emploi artistique de l'annexe 8 ; la `note` du
        /// metier dit lequel) ; ce que seul le personnel technique recoit ne le vise pas (`clauses::prime_anciennete`).
        /// `true` : un texte le range dans le personnel technique sans que la grille de la 3090 le classe (la filiere
        /// technique de la 1285 : le chauffeur-coursier, l'employe polyvalent). Absent : le catalogue ne le dit pas.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub personnel_technique: Option<bool>,
        pub minima: Minima,
        pub emploi: String,
        /// L'annexe de l'assurance chomage dont releve le metier quand il est tenu en contrat d'usage (8 ou 10). Absente :
        /// un EMPLOI PERMANENT DU SPECTACLE, qu'aucune des deux annexes ne nomme (l'ouvreur, le caissier, le serveur de
        /// cabaret, le charge de diffusion) : un CDD d'usage sur lui se dit (`caisse_conges::emploi_permanent_en_usage`), il ne releve
        /// ni de France Travail Spectacle ni de la caisse des Conges Spectacles, et declare « 999SPT »
        /// (`Metier::code_emploi_ft`). Seul un metier propre au catalogue l'est, sans code voisin (`BaseEmplois::tenue`).
        #[serde(default, with = "annexe_en_nombre::option", skip_serializing_if = "Option::is_none")]
        pub annexe: Option<AnnexeChomage>,
        /// L'annexe que la nomenclature France Travail donne au code, quand le catalogue en retient une autre.
        #[serde(default, with = "annexe_en_nombre::option", skip_serializing_if = "Option::is_none")]
        pub annexe_nomenclature: Option<AnnexeChomage>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub conventions: Option<Vec<Idcc>>,
        /// Les conventions dont le deroulant le montre sans que leur liste de l'annexe 8 le nomme.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub conventions_hors_liste: Option<Vec<Idcc>>,
        /// IDCC -> le metier que la liste de l'annexe 8 de cette convention nomme, quand elle ne nomme pas celui-ci et qu'une autre
        /// liste, ou la convention, les ecrit ensemble (« Réalisateur son/sonorisateur ») : la carte le propose.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub proche_sur_la_liste: Option<BTreeMap<Idcc, CodeEmploi>>,
        /// IDCC -> ce que l'avenant change a ce metier dans la liste de l'annexe 8 de cette convention.
        /// Une convention de `conventions` qui n'y est pas le nomme a toute date (sauf `conventions_hors_liste`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub sur_la_liste: Option<BTreeMap<Idcc, SurLaListe>>,
        /// IDCC -> le classement conventionnel du metier dans cette convention : la ligne de ses grilles (2121, 2412, 3252),
        /// ou la cle de la grille par classement d'une de ses parties (le groupe d'un emploi autre qu'artistique de la
        /// CCNEAC, XI.3 : `minima::Annexe::par_classement`, `Metier::cle_par_classement`).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub classement: Option<BTreeMap<Idcc, String>>,
        /// La classification de la CCNEAC qu'un metier portait (son groupe et l'emploi de XI.3), que son classement
        /// remplace (`classement`) : elle se lit encore dans le fichier d'une compagnie qui a cree un metier en le copiant
        /// (`config/metiers-crees.json`) et dans la fiche figee d'une paie, et ne dit rien.
        #[serde(default, deserialize_with = "socle::forme::non_lue", skip_serializing)]
        pub classification_1285: socle::forme::NonLue,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub classification_2642: Option<Fonction>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub classification_3090: Option<Classification3090>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub classification_3097: Option<Classification3097>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub note: Option<String>,
        /// Le code de la nomenclature que declare un metier du catalogue que la nomenclature ne nomme pas (son code est
        /// propre au catalogue, `CodeEmploi::propre_au_catalogue`), ou dont la table ART a ferme le code (`EmploiFt::fin` :
        /// il ne se declare plus) : le code ouvert le plus proche, propose et changeable, et la phrase qui le dit sur la carte.
        /// Absent : le metier declare son propre code. Un metier cree ne le porte pas : il a le sien
        /// (`MetierCree::code_declare`).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub code_declare: Option<CodeVoisin>,
        /// LE COMPLEMENT PCS-ESE (S21.G00.40.005) QUE LA NORME IMPOSE A SA PCS, quand elle en impose un
        /// (`fiche::CodePcsEse::complements_de_la_norme` : CCH-14, la 643a), celui de ces complements que dit son emploi
        /// (la `note` du metier dit pourquoi) : la DSN l'ecrit a la place du « 999SPT » de sa nature
        /// (`declarations::dsn::blocs_du_contrat`). Absent : sa PCS n'en impose aucun (`BaseEmplois::tenue` le tient).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub complement_pcs_ese: Option<crate::fiche::CodeEmploiFt>,
    }
}

socle::donnee_livree! {
    /// LE CODE VOISIN QUE DECLARE UN METIER DU CATALOGUE QUE LA NOMENCLATURE NE NOMME PAS, OU DONT LE CODE EST FERME
    /// (`FicheDuCatalogue::code_declare`) : un code ouvert de la nomenclature (S21.G00.40.005, CCH-18 : « une valeur présente dans
    /// la table de nomenclature des emplois du spectacle »), choisi par ce que le texte de la fonction dit (la meme famille,
    /// le meme travail ; la `note` du metier dit pourquoi), et la phrase que la carte d'un engagement de ce metier montre en
    /// gris (`engagement::charger_donnees`, un `Avis` d'information).
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct CodeVoisin {
        pub code: CodeEmploi,
        pub dit: String,
    }
}

impl FicheDuCatalogue {
    /// SON CLASSEMENT CONVENTIONNEL (S21.G00.40.002) DANS LA CONVENTION `idcc` : celui qu'elle dit autrement
    /// (`statut_selon_la_convention`), sinon `statut_conventionnel` ; ce que la DSN declare de lui non cadre
    /// (`Metier::statut_non_cadre`), et ce que montre l'onglet Metiers d'un metier cree.
    pub fn classement_dans(&self, idcc: Option<&Idcc>) -> StatutConventionnel {
        match self.statut_selon_la_convention.as_ref().zip(idcc).and_then(|(s, i)| s.get(i)) {
            Some(st) => *st,
            None => self.statut_conventionnel,
        }
    }
}

socle::donnee_livree! {
    /// La ligne de minima de chaque convention qui en donne une au metier (2642, 3097). La 3090 et la 1285 relevent leurs
    /// metiers dans leur table (`droit::minima::Convention::metiers`) ; la ligne qu'un metier y avait se lit encore dans le
    /// fichier d'une compagnie qui a cree un metier en le copiant (`config/metiers-crees.json`), et ne dit rien.
    #[derive(Debug, Clone, PartialEq, Default, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct Minima {
        #[serde(rename = "3090", default, deserialize_with = "socle::forme::non_lue", skip_serializing)]
        pub ccn_3090: socle::forme::NonLue,
        #[serde(rename = "1285", default, deserialize_with = "socle::forme::non_lue", skip_serializing)]
        pub ccn_1285: socle::forme::NonLue,
        #[serde(rename = "2642", skip_serializing_if = "Option::is_none")]
        pub ccn_2642: Option<CleDeGrille>,
        #[serde(rename = "3097", skip_serializing_if = "Option::is_none")]
        pub ccn_3097: Option<CleDeGrille>,
    }
}

impl Minima {
    /// La ligne de minima d'une convention qui n'en a qu'une (2642, 3097), ou `None`.
    pub fn ligne(&self, idcc: &Idcc) -> Option<&CleDeGrille> {
        if *idcc == crate::fiche::IDCC_2642 {
            self.ccn_2642.as_ref()
        } else if *idcc == crate::fiche::IDCC_3097 {
            self.ccn_3097.as_ref()
        } else {
            None
        }
    }
}

socle::donnee_livree! {
    /// La classification de la 3090 : la grille (technique, administratif) et le niveau.
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct Classification3090 {
        pub grille: CleDeGrille,
        pub niveau: CleDeGrille,
        /// Les niveaux entre lesquels la grille hesite pour ce metier, quand son intitule couvre plusieurs de ses fonctions
        /// (la `note` du metier dit lesquelles) ; `niveau` est le plus bas d'entre eux, pour l'aide seulement : seul
        /// l'engagement dit le sien (`Metier::niveau_sur`).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub parmi: Option<Vec<CleDeGrille>>,
        /// Le niveau du metier dans la grille administrative, quand le texte range aussi la meme fonction la (le souffleur :
        /// « Prompteur/souffleur » de la grille technique et « Souffleur » de la grille administrative, avenant du
        /// 21/07/2025, KALIARTI000053721751, sans dire laquelle s'applique) : l'avertissement compare la ligne au plus bas des
        /// deux (`engagement::minima`, `minimum_dans`), et l'aide de la ligne le met en tete et dit l'autre
        /// (`engagement::minima::CeQueFixeAuMetier::minimum_de_l_autre_grille`). Absent : une seule grille le range.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub administratif: Option<CleDeGrille>,
    }
}

socle::donnee_livree! {
    /// La fonction du metier dans la grille de la 2642.
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct Fonction {
        pub fonction: CleDeGrille,
    }
}

socle::donnee_livree! {
    /// La fonction du metier dans la grille de la 3097 (titre II), et l'emploi repere du titre IV qui donne le salaire d'un
    /// permanent (`minima-conventionnels.json`, `3097._permanents` : seuls les metiers qui le disent sont compares).
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct Classification3097 {
        pub fonction: CleDeGrille,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub titre_iv: Option<CleDeGrille>,
    }
}

/// `nomenclature-emplois-ft.json` : les codes emploi du spectacle de la table ART de la DSN (S21.G00.40.005), leur
/// libelle, leur annexe et, s'ils sont fermes, leur fin.
/// Ses cles sont les codes des metiers : la nomenclature est la liste des `CodeEmploi`, elle les fait (`lue`).
#[derive(Debug, Clone)]
pub struct Nomenclature {
    pub quoi: String,
    pub note: String,
    pub emplois: BTreeMap<CodeEmploi, EmploiFt>,
}

/// `nomenclature-emplois-ft.json` tel qu'ecrit : ses codes, avant d'etre ceux des metiers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NomenclatureLue {
    quoi: String,
    note: String,
    emplois: BTreeMap<String, EmploiFt>,
}

socle::table_relevee!(NomenclatureLue, "sources/dsn-nomenclatures/table-ART-20260924.txt", "sources/francetravail-nomenclature-emplois-spectacle-20161212.txt");

impl NomenclatureLue {
    /// La nomenclature : chacun de ses codes est un `CodeEmploi`.
    fn lue(self) -> R<Nomenclature> {
        Ok(Nomenclature { quoi: self.quoi, note: self.note, emplois: self.emplois.into_iter().map(|(code, e)| (CodeEmploi(code), e)).collect() })
    }
}

/// Un code de la nomenclature : son libelle et son annexe (8 technicien, 10 artiste), et, s'il est ferme, sa date de fin
/// de validite dans la table ART (`fin`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EmploiFt {
    pub libelle: String,
    #[serde(with = "annexe_en_nombre")]
    pub annexe: AnnexeChomage,
    /// LA FIN DE VALIDITE DU CODE dans la table ART du cahier DSN (`atelier/reference/sources/dsn-nomenclatures/
    /// table-ART-20260924.txt`, sixieme case) : apres elle, il ne se declare plus (CCH-18 : « une valeur présente dans
    /// la table de nomenclature des emplois du spectacle »). La nomenclature n'a un code ferme que si un metier du
    /// catalogue l'a pour cle : ce metier declare un code ouvert voisin (`FicheDuCatalogue::code_declare`,
    /// `BaseEmplois::tenue`), et aucun metier ne se cree sur un code ferme (`MetierCree::declarer`). Absente : le code
    /// est ouvert.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fin: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evolution_2016: Option<String>,
}

impl EmploiFt {
    /// Le code est ferme : la table ART lui donne une fin de validite.
    pub fn ferme(&self) -> bool {
        self.fin.is_some()
    }

    /// Sa fin de validite, si elle precede le `jour` : il ne se declare plus ce jour-la.
    pub fn ferme_avant(&self, jour: Jour) -> Option<Jour> {
        self.fin.filter(|fin| *fin < jour)
    }
}

const CATALOGUE_ILLISIBLE: &str = socle::du_logiciel!("Le catalogue des métiers livré avec le logiciel ne se lit pas.");

/// LA SEULE LECTURE D'`emplois-base.json`.
pub fn base() -> R<Arc<BaseEmplois>> {
    static CACHE: OnceLock<Arc<BaseEmplois>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/emplois-base.json"), CATALOGUE_ILLISIBLE, Ok)
}

/// Le catalogue livre se tient (`BaseEmplois::tenue`). Rangé dans le programme, il ne change plus apres la
/// compilation : il se controle dans la suite, avant qu'un binaire ne parte.
#[cfg(test)]
#[test]
fn le_catalogue_livre_se_tient() {
    if let Err(e) = base().and_then(|b| b.tenue()) {
        panic!("{}", e);
    }
}

impl BaseEmplois {
    /// Le catalogue, si chaque metier d'une annexe declare un code ouvert de la nomenclature : un code propre au catalogue,
    /// ou un code que la table ART a ferme (`EmploiFt::fin`), a son code voisin (`FicheDuCatalogue::code_declare`), un
    /// code ouvert de la nomenclature ; un code ouvert de la nomenclature n'en a pas. Un emploi permanent (sans annexe) a
    /// un code propre au catalogue, et aucun code voisin : il n'en declare aucun.
    #[cfg(test)]
    fn tenue(&self) -> R<()> {
        let nomenclature = nomenclature()?;
        let ferme = |c: &CodeEmploi| nomenclature.emplois.get(c).is_some_and(EmploiFt::ferme);
        for (code, f) in &self.emplois {
            let voisin_de_la_nomenclature = f.code_declare.as_ref().map(|v| !v.code.propre_au_catalogue() && v.code.numero_cree().is_none() && !ferme(&v.code));
            let attendu = ((code.propre_au_catalogue() || ferme(code)) && f.annexe.is_some()).then_some(true);
            if voisin_de_la_nomenclature != attendu {
                return Err(socle::echec::livree(&BASE, &format!("emplois.{}.code_declare", code)));
            }
            if f.annexe.is_none() && !code.propre_au_catalogue() {
                return Err(socle::echec::livree(&BASE, &format!("emplois.{}.annexe", code)));
            }
            // Une date de liste ne se dit que d'une convention du metier, dont la liste le nomme un jour.
            let date = |c: &Idcc| f.conventions.iter().flatten().any(|i| i == c) && !f.conventions_hors_liste.iter().flatten().any(|i| i == c);
            if !f.sur_la_liste.iter().flat_map(|l| l.keys()).all(date) {
                return Err(socle::echec::livree(&BASE, &format!("emplois.{}.sur_la_liste", code)));
            }
            // Le metier propose est du catalogue, et la liste qui ne nomme pas celui-ci le nomme.
            let nomme = |(c, v): (&Idcc, &CodeEmploi)| {
                (f.conventions_hors_liste.iter().flatten().any(|i| i == c) || f.sur_la_liste.as_ref().and_then(|l| l.get(c)) == Some(&SurLaListe::Sort))
                    && self.emplois.iter().find(|(k, _)| k == v).is_some_and(|(_, p)| p.conventions.iter().flatten().any(|i| i == c) && !p.conventions_hors_liste.iter().flatten().any(|i| i == c))
            };
            if !f.proche_sur_la_liste.iter().flatten().all(nomme) {
                return Err(socle::echec::livree(&BASE, &format!("emplois.{}.proche_sur_la_liste", code)));
            }
            // Le complement que la norme impose a sa PCS, et lui seul (CCH-14).
            let impose = f.pcs_ese.complements_de_la_norme();
            let tenu = match (impose, &f.complement_pcs_ese) {
                (None, None) => true,
                (Some(permis), Some(c)) => permis.contains(c),
                _ => false,
            };
            if !tenu {
                return Err(socle::echec::livree(&BASE, &format!("emplois.{}.complement_pcs_ese", code)));
            }
        }
        Ok(())
    }
}

/// LA SEULE LECTURE DE `nomenclature-emplois-ft.json`.
pub fn nomenclature() -> R<Arc<Nomenclature>> {
    static CACHE: OnceLock<Arc<Nomenclature>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/nomenclature-emplois-ft.json"), socle::du_logiciel!("La nomenclature des emplois France Travail livrée avec le logiciel ne se lit pas."), NomenclatureLue::lue)
}

/// Premiere lettre en majuscule, le reste en minuscules.
fn capitaliser(s: &str) -> String {
    s.chars().take(1).flat_map(char::to_uppercase).chain(s.chars().skip(1).flat_map(char::to_lowercase)).collect()
}

/// Un metier, par son code : celui du catalogue, ou, hors catalogue, celui de la nomenclature France Travail (un code
/// et une annexe ; ni PCS, ni niveau, ni minima), ou celui que la compagnie a cree (`MetierCree` : sa fiche est une
/// fiche du catalogue, copiee puis modifiee).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Metier {
    pub code: CodeEmploi,
    /// Le code de la nomenclature qu'il fait declarer (S21.G00.40.005) : le sien, sauf pour un metier cree ou un metier
    /// propre au catalogue (son voisin) ; aucun pour un emploi permanent (`FicheDuCatalogue::annexe`), qui declare
    /// « 999SPT » (`code_emploi_ft`).
    #[serde(skip)]
    code_declare: Option<CodeEmploi>,
    #[serde(flatten)]
    pub fiche: FicheDuMetier,
}

/// D'ou vient un metier : le catalogue, ou la nomenclature seule.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum FicheDuMetier {
    Catalogue(FicheDuCatalogue),
    Nomenclature(EmploiFt),
}

/// LE METIER FIGE : la forme ecrite d'un `Metier`, tel que le calcul d'une paie l'a lu : son code, le code qu'il fait
/// declarer, et sa fiche, du catalogue ou de la nomenclature. La fiche ecrite de chaque paie le garde
/// (`fiche::SalarieDuContrat`, `paies/AAAA-MM.json`) : la relecture d'une paie ecrite ne relit rien d'aujourd'hui (ni le
/// catalogue livre, ni `config/metiers-crees.json`). C'est donc une forme ecrite dans les fichiers des compagnies, comme
/// `FicheDuCatalogue` qu'il porte entiere : une cle qu'on y exigerait ou qu'on y retirerait se lit encore dans
/// l'ancienne forme (`atelier/AGENTS.md`, « Une mise à jour ne ferme jamais une compagnie »).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "MetierFigeLu")]
pub(crate) struct MetierFige {
    code: CodeEmploi,
    /// Absent : un emploi permanent, qui ne declare aucun code de la nomenclature (`Metier::code_declare`). Un metier
    /// fige ecrit avant qu'il le soit porte toujours le sien.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    code_declare: Option<CodeEmploi>,
    fiche: FicheFigee,
}

/// Ce que la porte lit d'un `MetierFige`, avant de le tenir : il declare un code si et seulement si sa fiche dit une
/// annexe (comme `metiers_crees`) ; sinon il ne se lit pas, plutot que de declarer « 999SPT » pour un metier d'une annexe.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MetierFigeLu {
    code: CodeEmploi,
    #[serde(default)]
    code_declare: Option<CodeEmploi>,
    fiche: FicheFigee,
}

impl TryFrom<MetierFigeLu> for MetierFige {
    type Error = String;
    fn try_from(m: MetierFigeLu) -> Result<MetierFige, String> {
        let annexe = match &m.fiche {
            FicheFigee::Catalogue(f) => f.annexe.is_some(),
            FicheFigee::Nomenclature(_) => true,
        };
        if m.code_declare.is_some() != annexe {
            return Err(format!("le métier {} ne dit pas le code qu'il déclare", m.code));
        }
        Ok(MetierFige { code: m.code, code_declare: m.code_declare, fiche: m.fiche })
    }
}

/// La fiche d'un `MetierFige`, qui dit d'ou elle vient (`FicheDuMetier`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FicheFigee {
    Catalogue(FicheDuCatalogue),
    Nomenclature(EmploiFt),
}

impl From<MetierFige> for Metier {
    fn from(m: MetierFige) -> Metier {
        let fiche = match m.fiche {
            FicheFigee::Catalogue(f) => FicheDuMetier::Catalogue(f),
            FicheFigee::Nomenclature(n) => FicheDuMetier::Nomenclature(n),
        };
        Metier { code: m.code, code_declare: m.code_declare, fiche }
    }
}

impl From<Metier> for MetierFige {
    fn from(m: Metier) -> MetierFige {
        let fiche = match m.fiche {
            FicheDuMetier::Catalogue(f) => FicheFigee::Catalogue(f),
            FicheDuMetier::Nomenclature(n) => FicheFigee::Nomenclature(n),
        };
        MetierFige { code: m.code, code_declare: m.code_declare, fiche }
    }
}

impl Metier {
    /// CE QUE LES LECTEURS D'UNE PAIE LISENT DE CE METIER : lui, sans ce qui ne fait que l'expliquer (la `note` du
    /// catalogue, la phrase du code voisin, `CodeVoisin::dit`, que la carte lit au catalogue du jour, l'evolution 2016
    /// et la fin de validite de la nomenclature, `EmploiFt::fin`, que seul le catalogue livre lit) : aucun lecteur ne les
    /// lit sur le metier d'une paie. Deux fiches de paie se comparent sur
    /// lui (`fiche::SalarieDuContrat::lit_comme`) : une note corrigee par une mise a jour ne fait pas une version de
    /// chaque paie.
    pub(crate) fn tel_que_lu(&self) -> Metier {
        let mut m = self.clone();
        match &mut m.fiche {
            FicheDuMetier::Catalogue(f) => {
                f.note = None;
                if let Some(v) = &mut f.code_declare {
                    v.dit.clear();
                }
            }
            FicheDuMetier::Nomenclature(n) => {
                n.evolution_2016 = None;
                n.fin = None;
            }
        }
        m
    }

    /// Le metier du catalogue de code `code` et de fiche `f` : il declare le code voisin de sa fiche, s'il en a un, sinon
    /// le sien ; un emploi permanent n'en declare aucun.
    fn du_catalogue(code: &CodeEmploi, f: &FicheDuCatalogue) -> Metier {
        let code_declare = match (&f.code_declare, f.annexe) {
            (Some(v), _) => Some(v.code.clone()),
            (None, Some(_)) => Some(code.clone()),
            (None, None) => None,
        };
        Metier { code: code.clone(), code_declare, fiche: FicheDuMetier::Catalogue(f.clone()) }
    }

    /// LE CODE EMPLOI QU'IL FAIT DECLARER (S21.G00.40.005) : un code de la nomenclature des emplois du spectacle, la
    /// table ART (CCH-18, `fiche::CodeEmploiFt`), le sien ou, pour un metier cree, celui que la compagnie lui a donne, ou,
    /// pour un metier du catalogue que la nomenclature ne nomme pas, le code voisin que le catalogue choisit ; pour un
    /// emploi permanent, que la nomenclature ne nomme pas et qu'aucune annexe ne range, « 999SPT » (CCH-18 : « "999SPT"
    /// pour les emplois permanents du spectacle »), que sa nature declare aussi (`contrats-base.json`, cdi et cdd).
    pub fn code_emploi_ft(&self) -> CodeEmploiFt {
        match &self.code_declare {
            Some(c) => CodeEmploiFt::du_metier(c),
            None => CodeEmploiFt::d_un_emploi_permanent(),
        }
    }

    /// EST-IL UN EMPLOI PERMANENT DU SPECTACLE, qu'aucune annexe de l'assurance chomage ne range
    /// (`FicheDuCatalogue::annexe`) ?
    pub fn emploi_permanent(&self) -> bool {
        self.annexe().is_none()
    }

    /// Le code voisin que le catalogue choisit pour lui et la phrase qui le dit, quand la nomenclature ne le nomme pas ou
    /// que la table ART a ferme son code (`FicheDuCatalogue::code_declare`) ; `None` sinon, et pour un metier cree.
    pub fn code_voisin(&self) -> Option<&CodeVoisin> {
        if self.code.numero_cree().is_some() {
            return None;
        }
        self.au_catalogue().and_then(|f| f.code_declare.as_ref())
    }

    /// Sa fiche du catalogue, ou `None` hors catalogue.
    pub fn au_catalogue(&self) -> Option<&FicheDuCatalogue> {
        match &self.fiche {
            FicheDuMetier::Catalogue(f) => Some(f),
            FicheDuMetier::Nomenclature(_) => None,
        }
    }

    /// Le libelle lisible : celui du catalogue, ou celui de la nomenclature en casse ordinaire.
    pub fn libelle(&self) -> String {
        match &self.fiche {
            FicheDuMetier::Catalogue(f) => f.libelle.clone(),
            FicheDuMetier::Nomenclature(n) => capitaliser(&n.libelle),
        }
    }

    /// Le libelle au feminin (hors catalogue, le meme).
    pub fn feminin(&self) -> String {
        match &self.fiche {
            FicheDuMetier::Catalogue(f) => f.feminin.clone(),
            FicheDuMetier::Nomenclature(n) => capitaliser(&n.libelle),
        }
    }

    /// La forme declaree de l'emploi (S21.G00.40.006).
    pub fn emploi(&self) -> &str {
        match &self.fiche {
            FicheDuMetier::Catalogue(f) => &f.emploi,
            FicheDuMetier::Nomenclature(n) => &n.libelle,
        }
    }

    /// L'annexe de l'assurance chomage : VIII (technicien) ou X (artiste) ; aucune pour un emploi permanent.
    pub fn annexe(&self) -> Option<AnnexeChomage> {
        match &self.fiche {
            FicheDuMetier::Catalogue(f) => f.annexe,
            FicheDuMetier::Nomenclature(n) => Some(n.annexe),
        }
    }

    /// Le statut : celui du catalogue ; hors catalogue, artiste pour l'annexe 10, technicien sinon.
    pub fn statut(&self) -> Statut {
        match &self.fiche {
            FicheDuMetier::Catalogue(f) => f.statut,
            FicheDuMetier::Nomenclature(n) if n.annexe == AnnexeChomage::X => Statut::Artiste,
            FicheDuMetier::Nomenclature(_) => Statut::Technicien,
        }
    }

    /// La famille du catalogue ; aucune hors du catalogue.
    pub fn famille(&self) -> Option<FamilleDeMetier> {
        self.au_catalogue().map(|f| f.famille)
    }

    /// La PCS-ESE du catalogue (hors catalogue : aucune).
    pub fn pcs_ese(&self) -> Option<&CodePcsEse> {
        self.au_catalogue().map(|f| &f.pcs_ese)
    }

    /// LA PCS-ESE DU METIER DANS LA CONVENTION `idcc`, pour la categorie `categorie` que lui donne le niveau dit ou la
    /// convention (`resoudre`) : celle que la convention lui donne au catalogue (`FicheDuCatalogue::pcs_selon_la_convention`) ;
    /// sinon celle que la table par categorie met a la place de la sienne (`BaseEmplois::pcs_par_categorie`) ; sinon la
    /// sienne. Celle que la compagnie a dite passe avant tout. Hors catalogue : aucune, la fiche la dit. La seule lecture de
    /// ces sources.
    pub fn pcs_ese_dans(&self, idcc: Option<&Idcc>, categorie: Option<crate::fiche::CategorieConventionnelle>) -> R<Option<CodePcsEse>> {
        let Some(f) = self.au_catalogue() else { return Ok(None) };
        let (sienne, arretee) = f.pcs_dans(idcc);
        let par_categorie = match categorie.filter(|_| !arretee) {
            Some(c) => base()?.pcs_par_categorie.get(&c).filter(|p| p.remplace.contains(sienne)).map(|p| p.pcs_ese.clone()),
            None => None,
        };
        // La table par categorie ne remplace pas cette PCS : c'est celle du catalogue.
        Ok(Some(match par_categorie {
            Some(p) => p,
            None => sienne.clone(),
        }))
    }

    /// LES PCS-ESE QUE LE METIER PEUT DECLARER, selon la convention et la categorie (`pcs_ese_dans`, chaque convention que
    /// son catalogue nomme et chaque categorie) : ce qu'une fiche de salarie peut dire de lui sans que rien ne cloche
    /// (`controler_fiche`), sans savoir sous quelle convention il travaille.
    fn pcs_qu_il_peut_declarer(&self) -> R<Vec<CodePcsEse>> {
        let Some(f) = self.au_catalogue() else { return Ok(Vec::new()) };
        let conventions = std::iter::once(None).chain(f.pcs_selon_la_convention.iter().flatten().map(|(i, _)| Some(i)));
        let mut out: Vec<CodePcsEse> = Vec::new();
        for idcc in conventions {
            for categorie in std::iter::once(None).chain(crate::fiche::CategorieConventionnelle::TOUTES.iter().copied().map(Some)) {
                if let Some(p) = self.pcs_ese_dans(idcc, categorie)? {
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
        Ok(out)
    }

    /// La classification 3090 du catalogue, ou `None`.
    pub fn classification_3090(&self) -> Option<&Classification3090> {
        self.au_catalogue().and_then(|f| f.classification_3090.as_ref())
    }

    /// LA CLE DE SA GRILLE PAR CLASSEMENT DANS LA CONVENTION `idcc` : son classement au catalogue
    /// (`FicheDuCatalogue::classement`), que la grille par classement d'une partie de la convention lit
    /// (`minima::Annexe::par_classement`, `minima::Convention::releve_du_metier`) : le groupe d'un emploi autre
    /// qu'artistique de la CCNEAC (XI.3). `None` : hors catalogue, ou le catalogue ne le classe pas dans cette convention.
    pub fn cle_par_classement(&self, idcc: &Idcc) -> R<Option<CleDeGrille>> {
        self.au_catalogue().and_then(|f| f.classement.as_ref()).and_then(|c| c.get(idcc)).map(|c| CleDeGrille::lire(c)).transpose()
    }

    /// Le niveau du metier dans la grille de fonctions technique (`classification_3090` de grille `technique`), que les
    /// grilles par niveau lisent (`minima::Convention::releve_du_metier`), ou `None`.
    pub fn niveau_technique(&self) -> Option<&crate::minima::CleDeGrille> {
        self.classification_3090().filter(|c| c.grille == crate::minima::TECHNIQUE).map(|c| &c.niveau)
    }

    /// Son niveau dans la grille de fonctions technique quand le catalogue le sait sans hesiter : `niveau_technique`, sauf
    /// un niveau choisi au plus bas parmi plusieurs (`Classification3090::parmi`), qui ne vaut que pour l'aide.
    pub fn niveau_sur(&self) -> Option<&crate::minima::CleDeGrille> {
        self.classification_3090().filter(|c| c.grille == crate::minima::TECHNIQUE && c.parmi.is_none()).map(|c| &c.niveau)
    }

    /// LE PERSONNEL DONT IL EST, qu'un texte vise en entier (`minima::Personnel`, `minima::RubriqueDUnPersonnel`) : un
    /// artiste ; le personnel technique (`du_personnel_technique`) ; le personnel administratif, celui que la grille de
    /// fonctions administrative classe. `None` : un emploi qu'un texte range hors du personnel technique sans le classer
    /// dans la grille administrative (le dramaturge) : seul un texte qui vise l'ensemble du personnel le vise
    /// (`minima::APersonnel::vise`), pas un texte qui nomme des personnels, fussent-ils tous.
    pub fn personnel(&self) -> Option<crate::minima::Personnel> {
        if self.statut() == Statut::Artiste {
            return Some(crate::minima::Personnel::Artistes);
        }
        if self.du_personnel_technique() {
            return Some(crate::minima::Personnel::PersonnelTechnique);
        }
        self.classification_3090().filter(|c| c.grille == crate::minima::ADMINISTRATIF).map(|_| crate::minima::Personnel::Administratifs)
    }

    /// EST-IL DU PERSONNEL TECHNIQUE ? Ni artiste, ni range hors du personnel technique par un texte
    /// (`FicheDuCatalogue::personnel_technique`), ni d'une autre grille de fonctions que la technique ; un metier
    /// qu'aucune grille ne classe en est (rien ne l'ecarte).
    pub fn du_personnel_technique(&self) -> bool {
        self.statut() != Statut::Artiste
            && self.au_catalogue().is_none_or(|f| f.personnel_technique != Some(false))
            && self.classification_3090().is_none_or(|c| c.grille == crate::minima::TECHNIQUE)
    }

    /// SON NIVEAU EST-IL A DIRE PAR L'ENGAGEMENT ? Un metier du personnel technique dont le catalogue ne sait pas le niveau
    /// sans hesiter (`niveau_sur`) : aucun texte ne le range, il est hors catalogue, ou la grille hesite. Seule la
    /// compagnie le sait : la carte le dit (`engagement::saisie::Carte::niveau`).
    pub fn niveau_a_dire(&self) -> bool {
        self.du_personnel_technique() && self.niveau_sur().is_none()
    }

    /// LES NIVEAUX QUE SON ENGAGEMENT PEUT DIRE, parmi ceux de la grille de fonctions `grille` de la convention du contrat
    /// (`minima::Convention::niveaux_de_la_grille`) : ceux entre lesquels la grille hesite pour lui
    /// (`Classification3090::parmi`), sinon tous.
    pub fn niveaux_possibles<T>(&self, grille: Vec<(CleDeGrille, T)>) -> Vec<(CleDeGrille, T)> {
        match self.classification_3090().and_then(|c| c.parmi.as_ref()) {
            Some(parmi) => grille.into_iter().filter(|(n, _)| parmi.contains(n)).collect(),
            None => grille,
        }
    }

    /// LE NIVEAU SUR LEQUEL SE PAIE UN MONTANT ET SE DECLARE UNE CATEGORIE (la base de la prime d'anciennete, le statut
    /// DSN) : celui que l'engagement dit (`dit`) quand il est a dire et que la grille peut le lui donner (`parmi`), sinon
    /// celui que le catalogue sait sans hesiter. Un niveau choisi au plus bas pour l'aide n'en est jamais un. `None` :
    /// personne ne le dit.
    pub fn niveau_paye<'a>(&'a self, dit: Option<&'a CleDeGrille>) -> Option<&'a CleDeGrille> {
        if self.niveau_a_dire() {
            let parmi = self.classification_3090().and_then(|c| c.parmi.as_ref());
            dit.filter(|n| parmi.is_none_or(|p| p.contains(n)))
        } else {
            self.niveau_sur()
        }
    }

    /// LE NIVEAU QUE LIT LE MINIMUM DE L'AIDE ET DE L'AVERTISSEMENT : celui qui se paie (`niveau_paye`), sinon celui du
    /// catalogue, le plus bas quand la grille hesite (`niveau_technique`).
    pub fn niveau_de_l_aide<'a>(&'a self, dit: Option<&'a CleDeGrille>) -> Option<&'a CleDeGrille> {
        match self.niveau_paye(dit) {
            Some(n) => Some(n),
            None => self.niveau_technique(),
        }
    }

    /// LA CATEGORIE DU NIVEAU QUE L'ENGAGEMENT DIT (`dit`, tel qu'il se paie : `niveau_paye`), dans la convention du
    /// contrat `idcc` qui range les niveaux de sa grille en categories (`categories_des_niveaux`). `None` : son niveau
    /// n'est pas a dire, l'engagement ne le dit pas, ou la convention ne range pas ses niveaux. Un niveau qu'elle ne range
    /// pas se refuse : le calcul qui en a besoin demande la case de la carte.
    fn categorie_du_niveau_dit(&self, idcc: Option<&Idcc>, dit: Option<&CleDeGrille>) -> R<Option<crate::fiche::CategorieConventionnelle>> {
        if !self.niveau_a_dire() {
            return Ok(None);
        }
        let Some(niveau) = self.niveau_paye(dit) else { return Ok(None) };
        let Some(categories) = categories_des_niveaux(idcc)? else { return Ok(None) };
        match categories.get(niveau) {
            Some(c) => Ok(Some(*c)),
            None => Err(socle::refus!(
                "Le niveau {} que la carte dit pour {} ({}) n'est pas un niveau de la grille de fonctions de la convention : en choisir un sur la carte de l'engagement (« Niveau dans la grille »).",
                niveau,
                self.libelle(),
                self.code
            )
            .reclasser(socle::echec::Classe::CaseExigee)),
        }
    }

    /// La liste de l'annexe 8 de la convention `idcc` nomme-t-elle ce metier, le `jour` (`SurLaListe`) ? Ce n'est pas le deroulant : un metier
    /// porte dans `conventions` les conventions dont le deroulant le montre, dont celles qui le portent sans que leur liste
    /// le nomme (`conventions_hors_liste`, et la regle de lecture des listes 6 et 7 dans la `note` de `emplois-base.json`).
    /// Un metier hors catalogue ne dit pas sur quelle liste il est : non. Un emploi permanent (sans annexe) n'est sur
    /// aucune liste : non.
    pub fn nomme_par_l_annexe8(&self, idcc: &Idcc, jour: &Jour) -> R<bool> {
        let Some(f) = self.au_catalogue().filter(|_| !self.emploi_permanent()) else { return Ok(false) };
        if !f.conventions.iter().flatten().any(|c| c == idcc) || f.conventions_hors_liste.iter().flatten().any(|c| c == idcc) {
            return Ok(false);
        }
        match f.sur_la_liste.as_ref().and_then(|l| l.get(idcc)) {
            Some(l) => l.nomme(jour),
            None => Ok(true),
        }
    }

    /// Le metier est-il cadre, faute de cle gardee d'une carte qui le dise, dans la convention du contrat `idcc` ? Le
    /// niveau que l'engagement dit (`dit`), quand il est a dire, le decide : cadre si la convention range ce niveau dans
    /// ses cadres (`categorie_du_niveau_dit` : les « Cadres » de la grille de fonctions de la 3090, art. 6.3,
    /// KALIARTI000028157356). Sinon `cadre_selon_la_convention` l'emporte pour la convention qu'il nomme (le dramaturge,
    /// cadre dans la 1285, art. XI.2.1, que la grille 3090 ne nomme pas : `cadre_par_defaut` dans la `note` de
    /// `emplois-base.json`) ; sinon `cadre_par_defaut`. Hors catalogue, sans niveau dit : `None`, seule la compagnie le
    /// sait (la fiche le dit).
    pub fn cadre_par_defaut(&self, idcc: Option<&Idcc>, dit: Option<&CleDeGrille>) -> R<Option<bool>> {
        if let Some(c) = self.categorie_du_niveau_dit(idcc, dit)? {
            return Ok(Some(c == crate::fiche::CategorieConventionnelle::Cadre));
        }
        Ok(self.au_catalogue().map(|f| match f.cadre_selon_la_convention.as_ref().zip(idcc).and_then(|(c, i)| c.get(i)) {
            Some(cadre) => *cadre,
            None => f.cadre_par_defaut,
        }))
    }

    /// Le defaut cadre de ce metier change-t-il d'une convention a l'autre (`cadre_selon_la_convention`) ? Une carte qui le
    /// dit garde alors ce qu'elle dit (`engagement::stock::en_forme`).
    pub fn cadre_selon_la_convention(&self) -> bool {
        self.au_catalogue().is_some_and(|f| f.cadre_selon_la_convention.as_ref().is_some_and(|c| !c.is_empty()))
    }

    /// LA CATEGORIE QUE LA CONVENTION `idcc` DONNE AU METIER quand elle le classe autrement que le defaut du catalogue
    /// (`FicheDuCatalogue::cadre_selon_la_convention`, `statut_selon_la_convention`) : cadre (`cadre`), sinon celle de son
    /// statut non cadre (`statut_non_cadre` : 05 agent de maitrise, 06 et 07 employe ; 04, cadre de la convention).
    /// `None` : elle ne le classe pas autrement, ou il est hors catalogue.
    fn categorie_selon_la_convention(&self, idcc: Option<&Idcc>, cadre: bool, dit: Option<&CleDeGrille>) -> R<Option<crate::fiche::CategorieConventionnelle>> {
        use crate::fiche::CategorieConventionnelle as C;
        let Some((f, idcc)) = self.au_catalogue().zip(idcc) else { return Ok(None) };
        let dite = f.cadre_selon_la_convention.as_ref().is_some_and(|c| c.contains_key(idcc)) || f.statut_selon_la_convention.as_ref().is_some_and(|s| s.contains_key(idcc));
        if !dite {
            return Ok(None);
        }
        if cadre {
            return Ok(Some(C::Cadre));
        }
        Ok(self.statut_non_cadre(Some(idcc), dit)?.map(|s| match s {
            StatutConventionnel::Cadre03 | StatutConventionnel::Cadre04 => C::Cadre,
            StatutConventionnel::AgentDeMaitrise => C::AgentDeMaitrise,
            StatutConventionnel::Employe06 | StatutConventionnel::Employe07 => C::Employe,
        }))
    }

    /// Le statut conventionnel DSN (40.002) du metier declare NON cadre pour la retraite complementaire (40.003 = 04).
    /// L'artiste-interprete : 05 (`statut_conventionnel` dans la `note` de `emplois-base.json` :
    /// « Non-cadres » de la 3090, art. 6.3, hors de la categorie cadre de la 1285, art. XI.2.1 ; 05 par l'exemple de la
    /// fiche net-entreprises 3344, l. 364-366).
    /// LA CATEGORIE QUE LA CONVENTION DU CONTRAT `idcc` DIT DU METIER, au niveau que l'engagement dit (`dit`), le decide
    /// d'abord (`clauses::categorie_du_non_cadre`, la lecture que les clauses font aussi) : « Le classement s'entend au
    /// sens de la convention collective applicable dans l'entreprise » (S21.G00.40.002,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`, l. 135-136). Cadre de la convention, 04 : la norme admet 04
    /// en 40.002 avec 04 « non cadre » en 40.003 (CCH-17, l. 169-174) ; agent de maitrise, 05 (l. 145) ; employe, le
    /// classement employe que le metier dit (06, 07), sinon celui de sa grille 3090 (06 administrative, 07 sinon). Un
    /// non-cadre que la convention ne range pas plus avant (la 2642), et une convention qui ne dit rien par le metier (la
    /// 1790, la 2121) : la suite, que rien ne fonde mieux. Le niveau que l'engagement dit, quand il est a dire, dans la
    /// convention du contrat qui range ses niveaux en categories (`categorie_du_niveau_dit`). Sinon : le statut du
    /// catalogue est celui de la convention `idcc` quand elle le dit autrement (`statut_selon_la_convention`), sinon
    /// `statut_conventionnel` ; et un niveau 3090 du catalogue de categorie cadre ou agent de maitrise se declare agent de
    /// maitrise (`non_cadre_de_la_categorie`) ; un niveau que cette table ne range pas se refuse.
    pub fn statut_non_cadre(&self, idcc: Option<&Idcc>, dit: Option<&CleDeGrille>) -> R<Option<StatutConventionnel>> {
        use crate::fiche::CategorieConventionnelle as C;
        if self.statut() != Statut::Artiste {
            match crate::clauses::categorie_du_non_cadre(idcc, self, dit)?.map(|l| l.categorie) {
                Some(C::Cadre) => return Ok(Some(StatutConventionnel::Cadre04)),
                Some(C::AgentDeMaitrise) => return Ok(Some(StatutConventionnel::AgentDeMaitrise)),
                Some(C::Employe) => {
                    let employe = |s: &StatutConventionnel| matches!(s, StatutConventionnel::Employe06 | StatutConventionnel::Employe07);
                    let dit_par_le_metier = self.classement_dit(idcc).filter(employe);
                    let du_catalogue = self.au_catalogue().map(|f| f.classement_dans(idcc)).filter(employe);
                    let de_la_grille = self.classification_3090().map(|c| non_cadre_de_la_categorie(C::Employe, &c.grille));
                    if let Some(s) = dit_par_le_metier.or(du_catalogue).or(de_la_grille) {
                        return Ok(Some(s));
                    }
                }
                _ => {}
            }
        }
        // Un niveau a dire ne se dit que d'un metier du personnel technique (`niveau_a_dire`) : sa grille est la technique.
        if let Some(c) = self.categorie_du_niveau_dit(idcc, dit)? {
            return Ok(Some(non_cadre_de_la_categorie(c, &crate::minima::TECHNIQUE)));
        }
        let du_catalogue = self.au_catalogue().map(|f| f.classement_dans(idcc));
        if let Some(st) = du_catalogue.filter(|s| *s != StatutConventionnel::Cadre04) {
            return Ok(Some(st));
        }
        if self.statut() == Statut::Artiste {
            return Ok(Some(StatutConventionnel::AgentDeMaitrise));
        }
        let Some(c) = self.classification_3090() else { return Ok(None) };
        // Le niveau du catalogue, sauf celui qu'il choisit au plus bas pour l'aide : seul l'engagement dit alors le sien.
        let niveau = if self.niveau_a_dire() { self.niveau_paye(dit) } else { Some(&c.niveau) };
        let Some(niveau) = niveau else { return Ok(None) };
        let categorie = categories_des_niveaux(Some(&crate::fiche::IDCC_3090))?
            .and_then(|par| par.get(niveau).copied())
            .ok_or_else(|| socle::echec::livree(&crate::clauses::FICHIER, &format!("conventions.3090.categories.par_niveau_3090.{}", niveau)))?;
        Ok(Some(non_cadre_de_la_categorie(categorie, &c.grille)))
    }

    /// LE CLASSEMENT NON CADRE QUE LE METIER DIT LUI-MEME dans la convention `idcc` (S21.G00.40.002) : celui que porte un
    /// metier cree ou une fiche du catalogue (`FicheDuCatalogue::classement_dans`), quand il n'est pas un classement de
    /// cadre. Ce n'est pas celui que `statut_non_cadre` deduit de la categorie d'un niveau (`non_cadre_de_la_categorie`) :
    /// celui-la ne dit rien de la categorie du salarie dans la convention. Un metier du catalogue dont le niveau est a dire
    /// (`niveau_a_dire`) porte un classement ecrit sans niveau : il ne dit rien d'un niveau de cadre que la carte lui donne.
    /// `None` : le metier ne le dit pas.
    pub fn classement_dit(&self, idcc: Option<&Idcc>) -> Option<StatutConventionnel> {
        if self.niveau_a_dire() && self.code.numero_cree().is_none() {
            return None;
        }
        self.au_catalogue().map(|f| f.classement_dans(idcc)).filter(|s| !s.cadre())
    }
}

/// CADRE OU NON, POUR UN CONTRAT : ce que la DSN declare (S21.G00.40.003, `declarations::dsn::statuts_du_contrat`) et
/// ce que les clauses lisent (`clauses::profil`) ; le bareme lit le meme statut categoriel (`bareme::est_cadre`). Le statut
/// categoriel que porte la fiche telle que l'engagement la voit (`sal`, apres `emploi_de` : celui que l'emploi de
/// l'engagement ecrit, du metier de sa carte, l'emporte) ; sinon le metier de la paie au catalogue (`metier`), quand la
/// convention du contrat `idcc` le dit non cadre au niveau que l'engagement dit (`niveau`). `None` : rien ne le dit sans
/// deviner.
pub fn cadre_du_contrat(sal: &crate::fiche::ChampsSalarie, metier: Option<&Metier>, idcc: Option<&Idcc>, niveau: Option<&CleDeGrille>) -> R<Option<StatutCategorielRc>> {
    if let Some(rc) = sal.statut_categoriel_rc.dite() {
        return Ok(Some(*rc));
    }
    match metier.filter(|m| m.au_catalogue().is_some()) {
        Some(m) if m.cadre_par_defaut(idcc, niveau)? == Some(false) => Ok(Some(StatutCategorielRc::NonCadre)),
        _ => Ok(None),
    }
}

/// LA CATEGORIE QUE LA CONVENTION `idcc` DONNE A CHAQUE NIVEAU DE SA GRILLE DE FONCTIONS (`categories.par_niveau_3090` de
/// `clauses-conventionnelles-base.json` : les « Cadres », « Agents de maîtrise » et « Employés » de la grille de l'art. 6.3
/// de la 3090, KALIARTI000028157356). `None` : elle ne range pas ses niveaux en categories.
pub fn categories_des_niveaux(idcc: Option<&Idcc>) -> R<Option<BTreeMap<CleDeGrille, crate::fiche::CategorieConventionnelle>>> {
    let t = crate::clauses::table()?;
    Ok(t.convention(idcc).and_then(|c| c.categories.as_ref()).and_then(|s| s.par_niveau_3090.clone()))
}

/// Le statut conventionnel DSN (40.002) d'un niveau de categorie `c` declare non cadre, dans la grille `grille`, hors de
/// ce que la convention du contrat dit du metier (`clauses::categorie_du_non_cadre`) : un cadre ou un agent de maitrise,
/// agent de maitrise (05) ; un employe, 06 dans la grille administrative, 07 sinon (`statut_conventionnel` dans la `note`
/// de `emplois-base.json`).
fn non_cadre_de_la_categorie(c: crate::fiche::CategorieConventionnelle, grille: &CleDeGrille) -> StatutConventionnel {
    use crate::fiche::CategorieConventionnelle as C;
    if [C::Cadre, C::AgentDeMaitrise].contains(&c) {
        StatutConventionnel::AgentDeMaitrise
    } else if *grille == crate::minima::ADMINISTRATIF {
        StatutConventionnel::Employe06
    } else {
        StatutConventionnel::Employe07
    }
}

/// Le metier que nomme le code emploi declare `code` (S21.G00.40.005), tel qu'il est ecrit, s'il est un code de la
/// nomenclature (`CodeEmploi::metier`). `None` sinon : un emploi permanent (« 999SPT »), un code d'une autre table.
pub fn metier(code: &CodeEmploiFt) -> R<Option<Metier>> {
    match CodeEmploi::de_la_nomenclature(code.as_ref())? {
        Some(c) => c.du_catalogue_ou_de_la_nomenclature().map(Some),
        None => Ok(None),
    }
}

/// LE METIER D'UNE PAIE, le seul chemin de ce qui lit le metier d'un engagement (son minimum et les rubriques que la
/// convention prevoit pour lui, les cases de la fiche que ce minimum lit, la liste de l'annexe 8, la prime d'anciennete,
/// les statuts que la DSN en lit) : celui que sa carte choisit (`choisi`, lu par
/// `CodeEmploi::metier`), sinon celui que nomme le code emploi declare `declare` (S21.G00.40.005 : une reprise, une
/// paie importee, une carte sans metier). Le code declare ne dit pas le metier quand la carte le dit : celui d'un metier
/// que la nomenclature ne nomme pas est son voisin (`FicheDuCatalogue::code_declare`), celui d'un metier cree, sa copie.
pub fn metier_paye(choisi: Option<&Metier>, declare: Option<&CodeEmploiFt>) -> R<Option<Metier>> {
    match (choisi, declare) {
        (Some(m), _) => Ok(Some(m.clone())),
        (None, Some(code)) => metier(code),
        (None, None) => Ok(None),
    }
}

/// LES SEPT CHAMPS DECLARES POUR UN METIER, tels que la fiche du salarie les ecrit : l'emploi declare et son libelle,
/// les codes PCS-ESE et France Travail, le statut, les statuts conventionnel (S21.G00.40.002) et categoriel de retraite
/// complementaire (S21.G00.40.003).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ChampsDuMetier {
    pub emploi: String,
    pub emploi_affichage: String,
    pub pcs_ese: Option<CodePcsEse>,
    pub code_emploi_ft: Option<CodeEmploiFt>,
    pub statut: Statut,
    pub statut_conventionnel: Option<StatutConventionnel>,
    pub statut_categoriel_rc: StatutCategorielRc,
}

impl ChampsDuMetier {
    /// Les cases de la fiche du salarie que le metier decide, son code compris : celles qu'il remplit quand on le
    /// choisit, et que la boite « Ce qui change » dit en une ligne, celle du metier.
    pub const CASES: [CaseSalarie; 7] = [
        CaseSalarie::CodeEmploiFt,
        CaseSalarie::EmploiAffichage,
        CaseSalarie::Emploi,
        CaseSalarie::PcsEse,
        CaseSalarie::Statut,
        CaseSalarie::StatutConventionnel,
        CaseSalarie::StatutCategorielRc,
    ];
}

/// Les sept champs declares pour le metier `m` (`emploi_affichage` compris), lu par `CodeEmploi::metier` (un metier cree
/// comme un autre), dans la convention du contrat `idcc`, au niveau que l'engagement dit (`niveau`, la case de sa carte).
/// `cadre` a `None` prend celui du metier (`Metier::cadre_par_defaut`, que le niveau dit decide, comme la PCS-ESE) ; seule la cle gardee
/// d'une carte ecrite avant le dit autrement (`saisie::Carte.cadre`).
pub fn resoudre(m: &Metier, cadre: Option<bool>, feminin: bool, idcc: Option<&Idcc>, niveau: Option<&CleDeGrille>) -> R<ChampsDuMetier> {
    let par_defaut = match cadre {
        Some(c) => Some(c),
        None => m.cadre_par_defaut(idcc, niveau)?,
    };
    let Some(est_cadre) = par_defaut else {
        return Err(socle::refus!("Le métier {} est hors catalogue : la fiche doit dire s'il est cadre.", repr(m.code.as_str())));
    };
    let libelle = if feminin { m.feminin() } else { m.libelle() };
    // La PCS-ESE suit la categorie du niveau dit (`BaseEmplois::pcs_par_categorie`), comme le cadre et le statut, pour
    // un metier dont le catalogue dit une PCS que la table remplace ; une carte qui garde sa cle `cadre` decide seule du
    // cadre, et garde la PCS du catalogue. Hors catalogue, la PCS reste celle de la fiche.
    // De meme, la PCS suit la categorie que la convention du contrat donne au metier quand elle le classe autrement que
    // le catalogue par defaut (`cadre_selon_la_convention`, `statut_selon_la_convention` : le programmateur, cadre dans la
    // 1285 ; l'infographiste, agent de maitrise dans la 1285).
    let categorie = match m.categorie_du_niveau_dit(idcc, niveau)? {
        Some(c) => Some(c),
        None => m.categorie_selon_la_convention(idcc, est_cadre, niveau)?,
    };
    // La PCS que la convention donne au metier quand elle le classe autrement que la fiche Insee de la sienne
    // (`Metier::pcs_ese_dans`).
    let pcs_ese = match cadre {
        None => m.pcs_ese_dans(idcc, categorie)?,
        Some(_) => m.pcs_ese().cloned(),
    };
    Ok(ChampsDuMetier {
        emploi: m.emploi().to_string(),
        emploi_affichage: libelle,
        pcs_ese,
        code_emploi_ft: Some(m.code_emploi_ft()),
        statut: m.statut(),
        statut_conventionnel: if est_cadre { Some(StatutConventionnel::Cadre04) } else { m.statut_non_cadre(idcc, niveau)? },
        statut_categoriel_rc: if est_cadre { StatutCategorielRc::Cadre } else { StatutCategorielRc::NonCadre },
    })
}

/// Les cases de `UNE_VALEUR_PAR_MOIS` d'une fiche, dans son ordre, chacune telle qu'ecrite : `None` quand elle est vide.
fn valeurs_par_mois(f: &FicheSalarie) -> [(CaseSalarie, Option<String>); 5] {
    fn portee<T: std::fmt::Display>(c: &Option<T>) -> Option<String> {
        c.as_ref().map(T::to_string)
    }
    [
        (UNE_VALEUR_PAR_MOIS[0], portee(&f.statut_categoriel_rc)),
        (UNE_VALEUR_PAR_MOIS[1], portee(&f.statut_conventionnel)),
        (UNE_VALEUR_PAR_MOIS[2], portee(&f.statut)),
        (UNE_VALEUR_PAR_MOIS[3], portee(&f.code_emploi_ft)),
        (UNE_VALEUR_PAR_MOIS[4], portee(&f.pcs_ese)),
    ]
}

/// Ce qu'un contrat paye au mois ne laisse pas changer en cours de mois : ce qui choisit la pile du bareme (le statut
/// artiste / technicien, la categorie cadre, le metier qui la dit a defaut de la fiche) et ce que le bloc 40 porte avec
/// une rubrique en bloc 41 (40.002, 40.003, 40.004). Le libelle de l'emploi n'en est pas : la DSN declare « la derniere
/// valeur connue » du mois (cahier technique 2026.1, § 2.1.2.4.2, p. 22).
const UNE_VALEUR_PAR_MOIS: [CaseSalarie; 5] = [CaseSalarie::StatutCategorielRc, CaseSalarie::StatutConventionnel, CaseSalarie::Statut, CaseSalarie::CodeEmploiFt, CaseSalarie::PcsEse];

/// La fiche salarie `cle` d'un contrat PAYE AU MOIS (CDI, CDD de droit commun), telle qu'elle vaut pour la periode payee
/// (`periode`) : lue a sa fin. Un permanent passe cadre, change de poste, obtient ou perd sa RQTH en
/// cours de contrat : la paie et la DSN du mois ou cela prend effet le disent.
///
/// UN CHANGEMENT DANS LA PERIODE REFUSE (`UNE_VALEUR_PAR_MOIS`) : une paie se calcule sur une seule pile de bareme
/// (regle 6). La paie d'un mois ou ces valeurs changent se decoupe en periodes elementaires aux jours du changement
/// (`jours_de_changement`, `periodes::bornes`, norme § 2.1.3.2, p. 28), et chaque periode lit sa fiche ici, sur ses
/// bornes : le refus ne garde que l'appel sur une periode qui n'aurait pas ete coupee. Le statut BOETH, qui ne change
/// pas la paie, peut changer en cours de mois (40.072 se renseigne « pour le contrat concerne dans la periode
/// declaree », p. 211 : celui de la fin).
pub fn emploi_du_mois(ctx: &Contexte, cle: &IdSalarie, periode: &Periode) -> R<FicheSalarie> {
    let au_debut = ctx.salarie_au(cle, &periode.debut())?;
    let a_la_fin = ctx.salarie_au(cle, &periode.fin())?;
    for ((c, avant), (_, apres)) in valeurs_par_mois(&au_debut).into_iter().zip(valeurs_par_mois(&a_la_fin)) {
        if avant == apres {
            continue;
        }
        let c = CaseDeFiche::from(c);
        let le = ctx.salarie_brut(cle).into_iter().flat_map(|b| b.depuis(c)).flatten().filter(|j| *j > periode.debut() && periode.contient(j)).last();
        let mois = periode.debut().mois_civil();
        let (premier, suivant) = (mois.premier_jour(), mois.suivant().premier_jour());
        let texte = |v: &Option<String>| match v {
            Some(v) => repr(v),
            None => "(vide)".to_string(),
        };
        let qui = [a_la_fin.prenom.portee(), a_la_fin.nom.portee()].into_iter().flatten().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(" ");
        return Err(socle::echec::a_la_cle(&format!(
            "{} : la fiche change une case {}({} -> {}), dans une période de paie qui n'est pas coupée à ce jour-là : une \
période se calcule sur une seule pile de barème. Dater le changement au premier jour d'un mois sur la fiche : le {} (il \
vaut pour tout ce mois-ci) ou le {} (il vaut à partir du mois suivant).",
            if qui.is_empty() { "Ce salarié".to_string() } else { qui },
            match le {
                Some(j) => format!("le {} ", j.jj_mm_aaaa()),
                None => "en cours de période ".to_string(),
            },
            texte(&avant),
            texte(&apres),
            premier.jj_mm_aaaa(),
            suivant.jj_mm_aaaa()
        ), c.nom(), ""));
    }
    Ok(a_la_fin)
}

/// Les jours de `periode`, apres son premier (la periode payee d'un contrat paye au mois), ou la fiche `cle` change
/// une valeur qui choisit la pile du bareme ou que le bloc 40 porte avec une rubrique en bloc 41 (`UNE_VALEUR_PAR_MOIS`) :
/// le `depuis` d'une de ces valeurs, quand la fiche de la veille et celle du jour different. C'est la que la paie du mois
/// se decoupe en periodes elementaires (`periodes::bornes` ; norme DSN 2026.1, § 2.1.3.2, p. 28 : « passage de non
/// cadre a cadre en cours de periode de paie »). Vide : le mois se paie d'un seul tenant.
pub fn jours_de_changement(ctx: &Contexte, cle: &IdSalarie, periode: &Periode) -> R<Vec<Jour>> {
    let Some(brute) = ctx.salarie_brut(cle) else {
        return Err(socle::refus!("La fiche salarié « {} » n'existe pas : sa paie au mois ne se découpe pas.", cle));
    };
    let mut jours: Vec<Jour> = Vec::new();
    for c in UNE_VALEUR_PAR_MOIS {
        jours.extend(brute.depuis(c.into()).into_iter().flatten().filter(|j| *j > periode.debut() && periode.contient(j)));
    }
    jours.sort();
    jours.dedup();
    let mut out = Vec::new();
    for j in jours {
        let (avant, apres) = (brute.au(&j.veille()?), brute.au(&j));
        if !avant.memes_cases(&apres, &UNE_VALEUR_PAR_MOIS) {
            out.push(j);
        }
    }
    Ok(out)
}

/// L'EMPLOI ECRIT : les six champs de l'emploi qu'une carte ecrit a la main, ou qu'un bulletin importe imprime, chacun
/// seulement quand il est dit. Un emploi qui ne dit rien n'est pas ecrit : sa case est vide (`EmploiEcrit::dit`). Son
/// libelle lisible n'en est pas un champ : l'engagement le resout (`EmploiEngagement`).
///
/// Emploi écrit : les six champs de l'emploi qu'une carte écrit à la main ou qu'un bulletin importé imprime, sans
/// libellé lisible ; un emploi qui n'en dit aucun n'est pas écrit, sa case est vide, `EmploiEcrit::dit`. La carte le
/// porte en une case, `engagement::saisie::Carte.emploi`, et un changement de la carte l'écrit entier, `{"case":
/// "emploi", "valeur": {…}}` ; chacun de ses champs reste un champ de la carte, `saisie::Champ`, qu'un avenant change
/// et retire seul ; l'import y pose l'emploi qu'un bulletin imprime, `EmploiEngagement.ecrit` ; la validation d'un
/// contrat d'usage y pose, dans sa propre écriture, celui que la case « Métier » d'une carte sans métier choisi montre,
/// avec son libellé, `Carte.emploi_affichage`, par un seul chemin, `engagement::emploi_montre` ; un contrat au mois lit
/// la fiche de son salarié à chaque mois, et une carte validée avant lui la lit aussi, comme elle s'écrivait ; deux
/// formes de la même carte ne comparent pas leur emploi, `stock::Saisie::emploi_comparable`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmploiEcrit {
    pub emploi: Option<String>,
    pub pcs_ese: Option<CodePcsEse>,
    pub code_emploi_ft: Option<CodeEmploiFt>,
    pub statut: Option<Statut>,
    pub statut_conventionnel: Option<StatutConventionnel>,
    pub statut_categoriel_rc: Option<StatutCategorielRc>,
}

impl EmploiEcrit {
    /// La case d'un emploi ecrit, lue (`deserialize_with`) : `null`, absente, ou un objet qui ne dit aucun champ, elle
    /// est vide.
    pub fn dit<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<EmploiEcrit>, D::Error> {
        Ok(Option::<EmploiEcrit>::deserialize(d)?.filter(|e| *e != EmploiEcrit::default()))
    }
}

/// L'EMPLOI D'UN ENGAGEMENT : ce qu'il dit de l'emploi qu'il fait declarer, le metier de sa carte resolu (`resoudre`)
/// sous ce que la carte ecrit a la main (`engagement::engagements`), ou ce qu'un bulletin importe imprime (`ecrit`) ; et
/// le libelle lisible de son metier, que l'engagement resout (`emploi_affichage`). Chaque champ seulement quand il est
/// dit, le reste vient de la fiche du salarie (`emploi_de`), sauf quand il est entier (`entier`). Ce n'est pas un metier
/// du catalogue (`Metier`). Il s'ecrit en un objet a plat, dans la paie ecrite et ce dont un engagement se fabrique
/// (`EmploiEngagementEcrit`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(from = "EmploiEngagementEcrit", into = "EmploiEngagementEcrit")]
pub struct EmploiEngagement {
    pub ecrit: EmploiEcrit,
    /// Le libelle lisible que l'engagement a resolu.
    pub emploi_affichage: Option<String>,
    /// L'EMPLOI EST TOUT ENTIER CELUI DE L'ENGAGEMENT : sa carte a ecrit l'emploi que sa case « Métier » montrait
    /// (`engagement::saisie::Carte::emploi_affichage`), et la fiche du salarie n'en dit plus rien (`emploi_de`) ; un champ
    /// qu'il ne dit pas reste vide (AGENTS : « le métier appartient à l'engagement, pas au salarié »).
    pub entier: bool,
}

/// La forme ecrite d'un `EmploiEngagement` : ses champs a plat. `entier` ne s'ecrit que vrai : une paie ecrite sans lui
/// lisait la fiche pour ce que son engagement ne disait pas.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct EmploiEngagementEcrit {
    emploi: Option<String>,
    emploi_affichage: Option<String>,
    pcs_ese: Option<CodePcsEse>,
    code_emploi_ft: Option<CodeEmploiFt>,
    statut: Option<Statut>,
    statut_conventionnel: Option<StatutConventionnel>,
    statut_categoriel_rc: Option<StatutCategorielRc>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    entier: bool,
}

impl From<EmploiEngagementEcrit> for EmploiEngagement {
    fn from(e: EmploiEngagementEcrit) -> EmploiEngagement {
        let EmploiEngagementEcrit { emploi, emploi_affichage, pcs_ese, code_emploi_ft, statut, statut_conventionnel, statut_categoriel_rc, entier } = e;
        EmploiEngagement { ecrit: EmploiEcrit { emploi, pcs_ese, code_emploi_ft, statut, statut_conventionnel, statut_categoriel_rc }, emploi_affichage, entier }
    }
}

impl From<EmploiEngagement> for EmploiEngagementEcrit {
    fn from(e: EmploiEngagement) -> EmploiEngagementEcrit {
        let EmploiEngagement { ecrit: EmploiEcrit { emploi, pcs_ese, code_emploi_ft, statut, statut_conventionnel, statut_categoriel_rc }, emploi_affichage, entier } = e;
        EmploiEngagementEcrit { emploi, emploi_affichage, pcs_ese, code_emploi_ft, statut, statut_conventionnel, statut_categoriel_rc, entier }
    }
}

/// La fiche salarie `sal` (lue a la date de la periode) telle qu'elle vaut POUR CET ENGAGEMENT : ce que l'engagement
/// dit l'emporte ; le reste vient de la fiche. Un emploi entier (`EmploiEngagement::entier`) remplace les sept champs de
/// l'emploi de la fiche, ceux qu'il ne dit pas compris : vides, le calcul qui en a besoin refuse en les nommant.
pub fn emploi_de(sal: &FicheSalarie, emploi: &EmploiEngagement) -> R<FicheSalarie> {
    let mut out = sal.clone();
    let dit = |v: &Option<String>| v.as_ref().filter(|s| !s.is_empty()).cloned();
    let eng = &emploi.ecrit;
    if emploi.entier {
        out.emploi = dit(&eng.emploi);
        out.emploi_affichage = dit(&emploi.emploi_affichage);
        out.pcs_ese = eng.pcs_ese.clone();
        out.code_emploi_ft = eng.code_emploi_ft.clone();
        out.statut = eng.statut;
        out.statut_conventionnel = eng.statut_conventionnel;
        out.statut_categoriel_rc = eng.statut_categoriel_rc;
        return Ok(out);
    }
    let pcs_ese = eng.pcs_ese.clone();
    let affichage = dit(&emploi.emploi_affichage);
    let statuts_dits = eng.statut.is_some() || eng.statut_conventionnel.is_some() || eng.statut_categoriel_rc.is_some();
    if dit(&eng.emploi).is_none() && eng.code_emploi_ft.is_none() && pcs_ese.is_none() && !statuts_dits && affichage.is_none() {
        return Ok(out);
    }
    if let Some(v) = dit(&eng.emploi) {
        out.emploi = Some(v);
    }
    if let Some(v) = pcs_ese {
        out.pcs_ese = Some(v);
    }
    if let Some(v) = &eng.code_emploi_ft {
        out.code_emploi_ft = Some(v.clone());
    }
    if let Some(v) = eng.statut {
        out.statut = Some(v);
    }
    if let Some(v) = eng.statut_conventionnel {
        out.statut_conventionnel = Some(v);
    }
    if let Some(v) = eng.statut_categoriel_rc {
        out.statut_categoriel_rc = Some(v);
    }
    // Un metier choisi sur la ligne : son libelle lisible aussi, tel que
    // l'engagement l'a resolu (au feminin si la fiche le dit) ; a defaut, le
    // libelle du catalogue.
    if let Some(a) = affichage {
        out.emploi_affichage = Some(a);
    } else if let Some(code) = &eng.code_emploi_ft {
        if sal.code_emploi_ft.dite() != Some(code) {
            let m = metier(code)?.ok_or_else(|| socle::refus!("Le métier {} de l'engagement n'est ni au catalogue ni dans la nomenclature France Travail.", repr(code)))?;
            out.emploi_affichage = Some(m.libelle());
        }
    }
    Ok(out)
}

// ------------------------------------------------------- les metiers crees

/// Les metiers que la compagnie a crees, sous sa racine (Configuration › Métiers).
pub const METIERS_CREES: CheminRelatif = CheminRelatif::du_moteur("config/metiers-crees.json");

/// `config/metiers-crees.json` : les metiers que la compagnie a crees, chacun copie d'un metier puis modifie.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetiersCrees {
    pub quoi: String,
    pub metiers: Vec<MetierCree>,
    /// LES CODES INSEE (PCS-ESE, S21.G00.40.004) QUE LA COMPAGNIE DONNE A DES METIERS DU CATALOGUE, a la place des leurs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub codes_insee: BTreeMap<CodeEmploi, CodePcsEse>,
}

impl MetiersCrees {
    /// Aucun metier cree, aucun code change.
    pub fn aucun() -> MetiersCrees {
        MetiersCrees { quoi: QUOI_METIERS_CREES.into(), metiers: Vec::new(), codes_insee: BTreeMap::new() }
    }
}

impl FicheDuCatalogue {
    /// SA PCS-ESE DANS LA CONVENTION `idcc`, avant la categorie que donne un niveau : celle que la compagnie a dite, sinon celle
    /// de la convention, sinon la sienne ; et si elle est arretee : la categorie n'en change plus les deux premieres.
    pub fn pcs_dans(&self, idcc: Option<&Idcc>) -> (&CodePcsEse, bool) {
        if self.pcs_de_la_compagnie == Some(true) {
            return (&self.pcs_ese, true);
        }
        match self.pcs_selon_la_convention.as_ref().zip(idcc).and_then(|(p, i)| p.get(i)) {
            Some(p) => (p, true),
            None => (&self.pcs_ese, false),
        }
    }

    /// LA PCS-ESE QUE LA COMPAGNIE DIT, d'un metier du catalogue (`MetiersCrees::codes_insee`) ou d'un metier qu'elle a
    /// cree : elle se declare telle quelle (`Metier::pcs_ese_dans`), et n'a plus le complement que la norme reservait a
    /// l'ancienne (`CodePcsEse::complements_de_la_norme`).
    pub fn dire_la_pcs(&mut self, pcs: CodePcsEse) {
        self.complement_pcs_ese = self.complement_pcs_ese.take().filter(|c| pcs.complements_de_la_norme().is_some_and(|l| l.contains(c)));
        self.pcs_ese = pcs;
        self.pcs_selon_la_convention = None;
        self.pcs_de_la_compagnie = Some(true);
    }
}

/// Ce que dit le fichier des metiers crees (`MetiersCrees::quoi`).
pub const QUOI_METIERS_CREES: &str = "Les métiers que cette compagnie a créés dans Configuration > Métiers : chacun copié d'un métier (copie_de), puis modifié. Son code (CIE- et un numéro) ne se déclare pas : la DSN déclare son code_declare, un code de la nomenclature des emplois du spectacle. Sa fiche à la forme d'un métier du catalogue (donnees/emplois-base.json). codes_insee : le code Insee que la compagnie donne à un métier du catalogue.";

socle::noms_fermes! {
    /// CADRE OU NON, tel que la creation d'un metier le dit (`metier-cree`) : la charge le dit, rien ne se suppose.
    Encadrement, "Cadre ou non" {
        Cadre = "cadre" : "Cadre",
        NonCadre = "non_cadre" : "Non cadre",
    }
}

/// UN METIER QUE LA COMPAGNIE A CREE (Leandre, 20/11/2026 : « On copie et on modifie ») : son code (`CodeEmploi::cree`),
/// le metier dont il est la copie (du catalogue, ou deja cree), le code de la nomenclature qu'il fait declarer
/// (S21.G00.40.005, CCH-18 : un code de la table des emplois du spectacle), et sa fiche, de la forme d'un metier du
/// catalogue : le moteur le lit comme eux (`CodeEmploi::metier`), un seul chemin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetierCree {
    pub code: CodeEmploi,
    pub copie_de: CodeEmploi,
    /// Le code de la nomenclature qu'il fait declarer (S21.G00.40.005), qui n'est jamais un code cree. Absent : la copie
    /// d'un emploi permanent, sans annexe (`FicheDuCatalogue::annexe`), qui n'en declare aucun (`metiers_crees` tient les
    /// deux ensemble).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_declare: Option<CodeEmploi>,
    pub fiche: FicheDuCatalogue,
}

impl MetierCree {
    /// Son metier, tel que le moteur le lit (`CodeEmploi::metier`).
    pub fn metier(&self) -> Metier {
        Metier { code: self.code.clone(), code_declare: self.code_declare.clone(), fiche: FicheDuMetier::Catalogue(self.fiche.clone()) }
    }

    /// UN METIER NON CADRE SE DECLARE AVEC UN CLASSEMENT QUE LA DSN ADMET D'UN NON-CADRE (S21.G00.40.002) : celui que la
    /// DSN lit de lui (`Metier::statut_non_cadre`, comme pour un metier du catalogue) est 04 (un cadre de la convention,
    /// CCH-17 l'admet avec 04 « non cadre »), 05, 06 ou 07. Sinon -- un classement 03, ou aucun -- il se refuse ici, en
    /// disant quoi choisir : sa categorie, que la DSN declare pour un salarie non cadre et que le logiciel ne devine pas.
    pub fn classement_qui_se_declare(&self) -> R<()> {
        if self.se_declare()? {
            return Ok(());
        }
        Err(socle::refus!(
            "Le métier {} ({}) n'est pas cadre, alors que la convention range cadre le métier copié : choisissez sa catégorie, que la DSN déclare, ou dites-le cadre. Rien n'est écrit.",
            self.fiche.libelle,
            self.code
        ))
    }

    /// Cadre, ou non cadre avec un classement non cadre dans chaque convention (`classement_qui_se_declare`).
    fn se_declare(&self) -> R<bool> {
        let m = self.metier();
        // Le classement de chaque convention qui le dit autrement, et celui de toutes les autres.
        let conventions = std::iter::once(None).chain(self.fiche.statut_selon_la_convention.iter().flatten().map(|(i, _)| Some(i)));
        let mut non_cadres = true;
        for idcc in conventions {
            non_cadres &= m.statut_non_cadre(idcc, None)?.is_some_and(|s| s != StatutConventionnel::Cadre03);
        }
        Ok(self.fiche.cadre_par_defaut || non_cadres)
    }

    /// SA COPIE NON CADRE DEMANDE-T-ELLE SA CATEGORIE ? Celle du metier `de` (du catalogue, ou deja cree), quand le
    /// classement qu'elle tiendrait de lui ne se declare pas (`classement_qui_se_declare`) : un metier que la convention
    /// range cadre. Un metier de la seule nomenclature ne se copie pas : non.
    pub fn copie_non_cadre_a_classer(de: &Metier) -> R<bool> {
        if de.au_catalogue().is_none() {
            return Ok(false);
        }
        Ok(!MetierCree::copie(de.code.clone(), de, de.libelle(), false)?.se_declare()?)
    }

    /// LA COPIE du metier `de` (du catalogue, ou deja cree) sous le code `code` : nommee `libelle` (au feminin aussi, qui
    /// se change ensuite), cadre ou non (`cadre`) dans toute convention ; le reste est celui de `de`, le code qu'il fait
    /// declarer compris. Un metier de la seule nomenclature n'a pas de fiche a copier.
    pub fn copie(code: CodeEmploi, de: &Metier, libelle: String, cadre: bool) -> R<MetierCree> {
        let Some(f) = de.au_catalogue() else {
            return Err(socle::refus!("Le métier {} n'est pas au catalogue : il ne se copie pas ; copiez un métier de la liste.", de.code));
        };
        let mut fiche = f.clone();
        fiche.feminin = libelle.clone();
        fiche.libelle = libelle;
        fiche.cadre_par_defaut = cadre;
        fiche.cadre_selon_la_convention = None;
        // La PCS qu'une convention lui donnait suivait la categorie qu'elle lui donnait : la copie dit la sienne partout.
        fiche.pcs_selon_la_convention = None;
        // Le code qu'il fait declarer est le sien (`MetierCree::code_declare`) : celui que sa copie declarait.
        fiche.code_declare = None;
        Ok(MetierCree { code, copie_de: de.code.clone(), code_declare: de.code_declare.clone(), fiche })
    }

    /// Son classement conventionnel non cadre (S21.G00.40.002), celui que la compagnie dit : dans toute convention.
    pub fn classer(&mut self, statut: StatutConventionnel) {
        self.fiche.statut_conventionnel = statut;
        self.fiche.statut_selon_la_convention = None;
    }

    /// Cadre ou non, dans toute convention.
    pub fn tenir_pour_cadre(&mut self, cadre: bool) {
        self.fiche.cadre_par_defaut = cadre;
        self.fiche.cadre_selon_la_convention = None;
        self.fiche.pcs_selon_la_convention = None;
    }

    /// LE CODE QU'IL FAIT DECLARER (S21.G00.40.005) devient `code`, un code de la nomenclature des emplois du spectacle
    /// (CCH-18 : « une valeur présente dans la table de nomenclature des emplois du spectacle », `fiche::CodeEmploiFt`) :
    /// l'annexe, le statut et les conventions dont la liste le nomme suivent ce code, tels que le catalogue les dit, sinon
    /// la nomenclature (un code hors catalogue n'est sur aucune liste : `Metier::nomme_par_l_annexe8`). Le reste de sa
    /// fiche, et le rattachement aux minima qu'il tient de sa copie, ne changent pas.
    pub fn declarer(&mut self, code: CodeEmploi) -> R<()> {
        if code.numero_cree().is_some() || code.propre_au_catalogue() {
            return Err(socle::refus!(
                "Le code {} n'est pas de la nomenclature de France Travail : un métier se déclare par un code de la nomenclature des emplois du spectacle (DSN, S21.G00.40.005).",
                code
            ));
        }
        let m = code.du_catalogue_ou_de_la_nomenclature()?;
        // Un code que la table ART a ferme ne se declare plus (CCH-18) : seul un metier du catalogue le garde pour cle, et
        // il dit le code ouvert voisin (`FicheDuCatalogue::code_declare`), celui que la phrase fait choisir.
        let nomenclature = nomenclature()?;
        if let Some(fin) = nomenclature.emplois.get(&code).and_then(|e| e.fin.as_ref()) {
            let ferme = format!("Le code {} est fermé depuis le {} dans la nomenclature des emplois du spectacle (DSN, S21.G00.40.005)", code, fin.jj_mm_aaaa());
            let voisin = m.au_catalogue().and_then(|c| c.code_declare.as_ref()).and_then(|v| nomenclature.emplois.get(&v.code).map(|e| (&v.code, e)));
            return Err(match voisin {
                Some((v, e)) => socle::refus!("{} : choisir le code ouvert voisin, {} ({}).", ferme, v, capitaliser(&e.libelle)),
                None => socle::refus!("{} : choisir un code ouvert.", ferme),
            });
        }
        let f = &mut self.fiche;
        match m.au_catalogue() {
            Some(c) => {
                f.annexe = c.annexe;
                f.annexe_nomenclature = c.annexe_nomenclature;
                f.statut = c.statut;
                f.conventions = c.conventions.clone();
                f.conventions_hors_liste = c.conventions_hors_liste.clone();
                f.proche_sur_la_liste = c.proche_sur_la_liste.clone();
                f.sur_la_liste = c.sur_la_liste.clone();
            }
            None => {
                f.annexe = m.annexe();
                f.annexe_nomenclature = None;
                f.statut = m.statut();
                f.conventions = None;
                f.conventions_hors_liste = None;
                f.proche_sur_la_liste = None;
                f.sur_la_liste = None;
            }
        }
        self.code_declare = Some(code);
        Ok(())
    }
}

/// La faute d'un fichier des metiers crees qui ne se lit pas : une phrase de l'onglet Metiers (`routes::metiers`), sans
/// chemin ; le fichier, `METIERS_CREES`.
pub const CREES_ILLISIBLES: &str = "Les métiers créés par la compagnie ne se lisent pas : leur fichier a été changé à la main ; le remettre tel que le logiciel l'a écrit.";

impl MetiersCrees {
    /// SES METIERS, s'ils tiennent (`mur::metiers_crees`, la seule lecture du fichier) : chaque code est celui d'un
    /// metier cree, une seule fois ; le code qu'il fait declarer est de la nomenclature, et il en a un si et seulement si
    /// sa fiche dit une annexe (un emploi permanent n'en declare aucun). Sinon `Classe::Illisible` : une lecture le passe
    /// et le dit (`routes::metiers`). Un code Insee se donne a un metier du catalogue, pas a un metier cree, qui dit le sien.
    pub fn verifies(&self) -> R<MetiersCrees> {
        if let Some(code) = self.codes_insee.keys().find(|c| c.numero_cree().is_some()) {
            return Err(socle::refus!("{} (métier {})", CREES_ILLISIBLES, code).reclasser(socle::echec::Classe::Illisible));
        }
        let mut vus = std::collections::BTreeSet::new();
        for m in &self.metiers {
            let declare_hors_nomenclature = m.code_declare.as_ref().is_some_and(|c| c.numero_cree().is_some() || c.propre_au_catalogue());
            let declare_selon_l_annexe = m.code_declare.is_some() == m.fiche.annexe.is_some();
            if m.code.numero_cree().is_none() || declare_hors_nomenclature || !declare_selon_l_annexe || m.fiche.code_declare.is_some() || !vus.insert(m.code.clone()) {
                return Err(socle::refus!("{} (métier {})", CREES_ILLISIBLES, m.code).reclasser(socle::echec::Classe::Illisible));
            }
        }
        Ok(self.clone())
    }
}

// ------------------------------------------------------------- l'interface

/// Un metier du catalogue tel qu'un deroulant le montre : son code, ses libelles, sa famille, son statut et son annexe,
/// sa PCS-ESE, s'il est cadre par defaut dans la convention de la compagnie, son niveau 3090, et les conventions dont le
/// deroulant le montre.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MetierDuDeroulant {
    pub code: CodeEmploi,
    pub libelle: String,
    pub feminin: String,
    pub famille: FamilleDeMetier,
    pub statut: &'static str,
    /// Aucune pour un emploi permanent (`FicheDuCatalogue::annexe`).
    #[serde(with = "annexe_en_nombre::option", skip_serializing_if = "Option::is_none")]
    pub annexe: Option<AnnexeChomage>,
    pub pcs_ese: CodePcsEse,
    pub cadre_par_defaut: bool,
    pub niveau_3090: Option<CleDeGrille>,
    /// Les conventions dont le deroulant le montre ; aucune pour un metier cree : celui de la compagnie se montre
    /// quelle que soit sa convention.
    pub conventions: Vec<Idcc>,
    /// Le metier dont il est la copie, pour un metier que la compagnie a cree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copie_de: Option<CodeEmploi>,
    /// Le code qu'il fait declarer (S21.G00.40.005), quand ce n'est pas le sien : pour un metier que la compagnie a cree,
    /// ou un metier du catalogue que la nomenclature ne nomme pas (son code voisin).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_declare: Option<CodeEmploi>,
}

/// Le catalogue du spectacle vivant puis les metiers que la compagnie a crees (`crees`, lus par `metiers_crees`), le cadre
/// de chaque metier lu dans la convention `idcc`, pour un deroulant, dans l'ordre des fichiers.
pub fn catalogue(idcc: Option<&Idcc>, crees: &[MetierCree]) -> R<Vec<MetierDuDeroulant>> {
    let du_deroulant = |code: &CodeEmploi, f: &FicheDuCatalogue, cree: Option<&MetierCree>| -> R<MetierDuDeroulant> {
        let m = Metier::du_catalogue(code, f);
        Ok(MetierDuDeroulant {
            cadre_par_defaut: m.cadre_par_defaut(idcc, None)?.ok_or_else(|| socle::refus!("Métier {} : le catalogue ne dit pas s'il est cadre.", repr(code.as_str())))?,
            code: code.clone(),
            libelle: f.libelle.clone(),
            feminin: f.feminin.clone(),
            famille: f.famille,
            statut: f.statut.as_str(),
            annexe: f.annexe,
            pcs_ese: f.pcs_ese.clone(),
            niveau_3090: f.classification_3090.as_ref().map(|c| c.niveau.clone()),
            conventions: match cree {
                Some(_) => Vec::new(),
                None => f.conventions.iter().flatten().cloned().collect(),
            },
            copie_de: cree.map(|c| c.copie_de.clone()),
            code_declare: match cree {
                Some(c) => c.code_declare.clone(),
                None => f.code_declare.as_ref().map(|v| v.code.clone()),
            },
        })
    };
    // Les metiers du catalogue livre ne dependent que de la convention : ils se font une fois par processus et par
    // convention, et chaque appel les reprend.
    type DuCatalogue = std::sync::Mutex<std::collections::HashMap<Option<Idcc>, Arc<Vec<MetierDuDeroulant>>>>;
    static DU_CATALOGUE: OnceLock<DuCatalogue> = OnceLock::new();
    let faits = DU_CATALOGUE.get_or_init(Default::default);
    let deja = socle::memoire::tenu(faits).get(&idcc.cloned()).cloned();
    let du_livre = match deja {
        Some(l) => l,
        None => {
            let l = Arc::new(base()?.emplois.iter().map(|(code, f)| du_deroulant(code, f, None)).collect::<R<Vec<_>>>()?);
            socle::memoire::tenu(faits).insert(idcc.cloned(), l.clone());
            l
        }
    };
    let mut out = Vec::with_capacity(du_livre.len() + crees.len());
    out.extend(du_livre.iter().cloned());
    for c in crees {
        out.push(du_deroulant(&c.code, &c.fiche, Some(c))?);
    }
    Ok(out)
}

/// Un intitule tel qu'on le compare : sans casse, sans accents, sans espaces ni ponctuation de bord.
fn compare(t: &str) -> String {
    socle::texte::jetons(t).concat()
}

/// Les metiers du catalogue par intitule compare (`compare`) : son libelle, son feminin et sa forme declaree, chacun
/// avec `vrai` quand il ne se lit qu'au feminin. Le catalogue est livre : l'index se fait une fois.
fn par_intitule_compare() -> R<&'static BTreeMap<String, Vec<(CodeEmploi, bool)>>> {
    static INDEX: OnceLock<BTreeMap<String, Vec<(CodeEmploi, bool)>>> = OnceLock::new();
    if let Some(i) = INDEX.get() {
        return Ok(i);
    }
    let mut index: BTreeMap<String, Vec<(CodeEmploi, bool)>> = BTreeMap::new();
    for (code, f) in &base()?.emplois {
        let (libelle, feminin, emploi) = (compare(&f.libelle), compare(&f.feminin), compare(&f.emploi));
        let mut cles = vec![libelle.clone(), feminin.clone(), emploi];
        cles.sort();
        cles.dedup();
        for cle in cles.into_iter().filter(|c| !c.is_empty()) {
            let au_feminin = feminin == cle && libelle != cle;
            index.entry(cle).or_default().push((code.clone(), au_feminin));
        }
    }
    Ok(INDEX.get_or_init(|| index))
}

/// Le metier du catalogue qu'un intitule imprime nomme (un bulletin d'un logiciel precedent : « MUSICIEN »), compare
/// sans casse ni accents a son libelle, a son feminin et a sa forme declaree. `(metier, feminin)` quand un seul metier
/// porte cet intitule ; `None` quand aucun, ou plusieurs (« SCRIPTE ») : on ne choisit pas entre eux.
pub fn par_intitule(intitule: &str) -> R<Option<(Metier, bool)>> {
    match par_intitule_compare()?.get(&compare(intitule)).map(Vec::as_slice) {
        Some([(code, feminin)]) => Ok(Some((code.du_catalogue_ou_de_la_nomenclature()?, *feminin))),
        _ => Ok(None),
    }
}

/// IDCC -> le nom court de la convention.
pub fn noms_des_conventions() -> R<BTreeMap<Idcc, String>> {
    Ok(base()?.conventions.clone())
}

/// Les familles du catalogue, dans l'ordre ou les
/// montrer : les artistes d'abord, parce que c'est le cas de presque toutes
/// les paies.
pub fn familles() -> R<Vec<FamilleDeMetier>> {
    use FamilleDeMetier as F;
    const ORDRE: [FamilleDeMetier; 12] = [
        F::Artistes, F::Musique, F::CirqueEtRue, F::MiseEnSceneEtCreation, F::RegieEtPlateau, F::Son, F::Lumiere,
        F::DecorEtConstruction, F::CostumeCoiffureMaquillage, F::ProductionEtAdministration, F::AccueilEtBilletterie,
        F::AudiovisuelDansLeSpectacle,
    ];
    let vues: std::collections::BTreeSet<FamilleDeMetier> = base()?.emplois.iter().map(|(_, f)| f.famille).collect();
    let mut out: Vec<FamilleDeMetier> = ORDRE.iter().copied().filter(|f| vues.contains(f)).collect();
    out.extend(vues.iter().copied().filter(|f| !ORDRE.contains(f)));
    Ok(out)
}

/// L'EMPLOI PERMANENT DU CATALOGUE (sans annexe) dont l'emploi est `emploi` (`FicheDuCatalogue::emploi`, celui que la
/// fiche d'un salarie ecrit de son metier), quand un seul le porte ; `None` sinon (un emploi que le catalogue n'a pas).
fn emploi_permanent_nomme(emploi: &str) -> R<Option<Metier>> {
    let emploi = emploi.trim();
    if emploi.is_empty() {
        return Ok(None);
    }
    let base = base()?;
    let mut trouves = base.emplois.iter().filter(|(_, f)| f.annexe.is_none() && f.emploi == emploi).map(|(code, _)| code);
    match (trouves.next(), trouves.next()) {
        (Some(code), None) => code.du_catalogue_ou_de_la_nomenclature().map(Some),
        _ => Ok(None),
    }
}

/// CE QUE LES CONVENTIONS DISENT D'UN EMPLOI PERMANENT, qui le range hors de leurs artistes (le statut technicien du
/// catalogue, `statut` dans la `note` de `emplois-base.json`) : la grille de fonctions de la 3090 qui le classe
/// (`classification_3090`, art. 6.3, KALIARTI000028157356), son groupe parmi les emplois autres qu'artistiques de la
/// 1285 (`classement`, art. XI.3, KALIARTI000046655294) ; sans l'une ni l'autre, la filiere salle et restauration des
/// cabarets de la 3090, qui seule range ses autres emplois permanents (art. 6.3, « emplois spécifiques « cabarets » »).
fn rangement_hors_des_artistes(m: &Metier) -> String {
    let mut dits = Vec::new();
    if let Some(c) = m.classification_3090() {
        dits.push(if c.grille == crate::minima::ADMINISTRATIF {
            "la convention du théâtre privé le range dans sa grille des emplois administratifs et commerciaux".to_string()
        } else {
            "la convention du théâtre privé le range dans sa grille des emplois techniques".to_string()
        });
    }
    if let Some(groupe) = m.au_catalogue().and_then(|f| f.classement.as_ref()).and_then(|c| c.get(&crate::clauses::IDCC_CCNEAC)) {
        dits.push(format!("la convention des entreprises artistiques et culturelles le range dans ses emplois autres qu'artistiques ({})", groupe.replace('_', " ")));
    }
    if dits.is_empty() {
        dits.push("la convention du théâtre privé le range dans sa filière salle et restauration des cabarets".to_string());
    }
    dits.join(", et ")
}

/// Ce qu'une fiche salarie declare (son code emploi, son emploi, son statut, sa PCS-ESE ; vide : elle ne le dit pas),
/// confronte au catalogue. Des phrases d'avertissement, jamais d'erreur : la fiche peut avoir raison contre le catalogue.
pub fn controler_fiche(code: &CodeEmploiFt, emploi: &str, statut: &str, pcs_ese: &str) -> R<Vec<String>> {
    let mut avis = Vec::new();
    // « 999SPT » ne nomme aucun metier de la nomenclature : il dit un emploi permanent (CCH-18, `CodeEmploiFt`), que la
    // fiche nomme par son emploi ; un emploi que le catalogue n'a pas ne se confronte a rien.
    let m = if code.est_permanent() {
        match emploi_permanent_nomme(emploi)? {
            Some(m) => m,
            None => return Ok(avis),
        }
    } else {
        match metier(code)? {
            Some(m) => m,
            None => {
                avis.push(format!("Code emploi France Travail {} inconnu de la nomenclature (S21.G00.40.005).", repr(code)));
                return Ok(avis);
            }
        }
    };
    let libelle = m.libelle();
    // Un code de la nomenclature nomme toujours un metier d'une annexe (`BaseEmplois::tenue`) ; un emploi permanent n'en a pas.
    if !statut.is_empty() && statut != m.statut().as_str() {
        avis.push(match m.annexe() {
            Some(a) => format!("Le code emploi {} ({}) est de l'annexe {}, donc {} ; la fiche dit {}.", code, libelle, a.numero(), m.statut(), repr(statut)),
            None => format!("{} : {}, donc {} ; la fiche dit {}.", libelle, rangement_hors_des_artistes(&m), m.statut(), repr(statut)),
        });
    }
    // La PCS que le metier peut declarer selon la convention qui l'emploie et la categorie qu'elle lui donne
    // (`Metier::pcs_qu_il_peut_declarer`) : la fiche du salarie ne dit pas sous quelle convention il travaille.
    let attendues = m.pcs_qu_il_peut_declarer()?;
    if !pcs_ese.is_empty() && !attendues.is_empty() && !attendues.iter().any(|a| a.to_string().to_lowercase() == pcs_ese.to_lowercase()) {
        let dites: Vec<String> = attendues.iter().map(|a| a.to_string()).collect();
        avis.push(format!("PCS-ESE {} pour {} ; le catalogue attend {} (fiche Insee de la rubrique).", pcs_ese, libelle, dites.join(" ou ")));
    }
    Ok(avis)
}
