//! LA LIGNE DE PAIE : une rubrique, et les valeurs que sa forme porte. Une variante par forme, declaree ici, l'etiquette
//! `forme` ecrite par le moteur :
//! - celles qu'une personne (ou un LLM) saisit, rangees a la porte (`LigneDonnee::ranger`) selon ce que le catalogue
//!   demande de leur rubrique (`saisie`, et la nature `frais`) : `unites`, `unites_et_heures`, `frais`, `pourcentage`,
//!   `montant`, `avantage_en_nature` ;
//! - celles que le moteur compose (`composee` : un contrat paye au mois, `conges::lignes_du_mois`, `heures_en_plus`, le
//!   solde, la part des frais au-dela de leur limite), et celles d'un arret (`retenue_arret`, `imprevus`), de ses
//!   indemnites journalieres et de son maintien (`indemnite_journaliere`, `maintien`, `maintien.rs`) ;
//! - celle qu'un bulletin importe imprime (`importee`, `importe::LigneImprimee`).
//!
//! Ses nombres sont des decimaux exacts, ecrits en texte ; une case pas encore remplie est `null`. Une fois rangee, la
//! ligne se relit strictement, sans retourner au catalogue.

use std::collections::BTreeMap;

use droit::autre_revenu_brut::AutreElementDeRevenuBrut;
use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Regles, Unite};
use serde::{Deserialize, Serialize};
use socle::forme::Nombre;

use socle::date::{Duree, EnMois, Jour};
use socle::mois::Mois;
use socle::valeur_de_texte::Rang;
use socle::echec::{Echec, R};
use socle::grandeurs::{Coefficient, courte, Heures, HeuresParUnite, Jours, Montant, MontantUnitaire, NombreDeMois, Par, ParUnite, sans_zero, StrictementPositif, Taux};

/// UNE DATE D'UNE LIGNE : le jour nu (`"2026-10-02"`), ou detaille quand il dit sa quantite, ou il se joue ou ce que le
/// contrat en dit (`{"jour": "2026-10-02", "quantite": {"heures": "4"}, "lieu": "Berlin", "detail": "2 services"}`,
/// `JourDeLigne`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DateDeLigne {
    Nue(Jour),
    Detaillee(JourDeLigne),
}

/// UN JOUR D'UNE LIGNE QUI DIT CE QU'IL PORTE : sa quantite, dans l'unite de la ligne (4 des 10 heures d'une ligne ;
/// Leandre, 25/11/2026 : « si je mets 3 jours, 12 heures, il met 4 heures par jour »), et ou il se joue. Chacun ne
/// s'ecrit que s'il est dit ; une date qui ne dit ni l'un ni l'autre est nue. Une ligne dont aucun jour ne dit sa
/// quantite porte sur chacun sa part de son total, le reste sur les premiers ; des qu'un jour dit la sienne, un jour qui
/// n'en dit pas est vide (`LignePaie::quantites_des_jours`). Son detail (`detail`) est ce que le contrat ecrit en dit,
/// apres sa quantite (Leandre, 29/11/2026 : « on pourrait lire vendredi 20 novembre, un cachet. Et là, il faudrait qu'il
/// y ait un petit champ juste à côté ») : un texte libre, facultatif, que seul le contrat ecrit lit
/// (`documents::avenant`) ; ni la paie ni une declaration ne le lisent (`LignePaie::sans_le_detail`).
/// Ses cases cochees (`cases` : `["amplitude"]`, `["restaurant"]`, `CaseCochee`, celles de `cases_du_jour`) ne
/// s'ecrivent que cochees ; une ligne ecrite avant elles n'en dit aucune, et se lit telle quelle. Ses heures par unite
/// (`heures` : les heures de chacun de ses services ce jour-la ; maquette validee par Leandre le 02/12/2026, la colonne
/// « Heures » du « Détail ») ne se disent que sur une ligne qui dit ses heures (`UnitesEtHeures`), a la place que leur
/// donne `UnitesEtHeures::tenue`, et sur un jour du mois ou sa carte vit : un jour d'un mois suivant n'en porte jamais.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JourDeLigne {
    pub jour: Jour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantite: Option<QuantiteDeLigne>,
    #[serde(default, with = "texte_option", skip_serializing_if = "Option::is_none")]
    pub heures: Option<HeuresParUnite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lieu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, deserialize_with = "cases_lues", skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<CaseCochee>,
    /// LA FACTURE DE CE JOUR, par unite (celle d'une nuit, d'un repas, d'une journee), que la compagnie garde : ce qui
    /// depasse la limite d'un frais s'exonere jusqu'a elle, sans depasser son taux (BOSS, frais professionnels, § 120 et
    /// § 270 ; `crate::frais_au_dela`). Vide : aucune facture, ce qui depasse la limite entre dans le brut. Elle ne
    /// s'ecrit que tapee.
    #[serde(default, with = "texte_option", skip_serializing_if = "Option::is_none")]
    pub facture: Option<MontantUnitaire>,
    /// Le palier de l'affectation sur un meme lieu ce jour-la, quand il baisse la limite d'un grand deplacement : a partir
    /// du 4e mois (arrete du 4 septembre 2025, art. 5, II). Le moteur le compte a l'ecriture de la carte
    /// (`crate::proposer_les_paliers`) ; la limite le lit (`crate::frais_au_dela`). Absent : la limite du I.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub affectation: Option<PalierDAffectation>,
}


impl DateDeLigne {
    /// Le palier de l'affectation que le jour dit (`JourDeLigne::affectation`) ; `None` : il n'en dit pas.
    pub fn affectation(&self) -> Option<PalierDAffectation> {
        match self {
            DateDeLigne::Detaillee(d) => d.affectation,
            DateDeLigne::Nue(_) => None,
        }
    }

    /// La meme date, au palier `p` (aucun : `None`), le reste garde.
    pub(crate) fn au_palier(&self, p: Option<PalierDAffectation>) -> DateDeLigne {
        DateDeLigne::rangee(JourDeLigne { affectation: p, ..self.ce_qu_il_dit() })
    }

    /// Le jour.
    pub fn jour(&self) -> Jour {
        match self {
            DateDeLigne::Nue(j) => *j,
            DateDeLigne::Detaillee(d) => d.jour,
        }
    }

    /// Le lieu que la date dit d'elle-meme, tel qu'il est ecrit ; `None` s'il est vide.
    pub fn lieu(&self) -> Option<String> {
        match self {
            DateDeLigne::Detaillee(JourDeLigne { lieu: Some(lieu), .. }) if !lieu.is_empty() => Some(lieu.clone()),
            _ => None,
        }
    }

    /// La quantite que la date dit porter, dans l'unite de sa ligne ; `None` : elle n'en dit pas (ce qu'elle porte alors,
    /// `LignePaie::quantites_des_jours`).
    pub fn quantite(&self) -> Option<QuantiteDeLigne> {
        match self {
            DateDeLigne::Detaillee(d) => d.quantite,
            DateDeLigne::Nue(_) => None,
        }
    }

    /// Ce que le contrat ecrit dit de la date, apres sa quantite (`JourDeLigne::detail`), tel qu'il est ecrit ; `None`
    /// s'il est vide (des blancs seuls le sont).
    pub fn detail(&self) -> Option<String> {
        match self {
            DateDeLigne::Detaillee(JourDeLigne { detail: Some(d), .. }) if !d.trim().is_empty() => Some(d.clone()),
            _ => None,
        }
    }

    /// Le jour `jour`, au lieu `lieu` s'il est dit.
    pub fn au(jour: Jour, lieu: String) -> DateDeLigne {
        DateDeLigne::de(jour, None, Some(lieu), None)
    }

    /// Le jour `jour`, sa quantite `quantite`, son lieu `lieu` et son detail `detail` quand ils sont dits (un lieu vide, un
    /// detail fait de blancs ne le sont pas) ; aucun : nu.
    pub fn de(jour: Jour, quantite: Option<QuantiteDeLigne>, lieu: Option<String>, detail: Option<String>) -> DateDeLigne {
        DateDeLigne::rangee(JourDeLigne { jour, quantite, heures: None, lieu, detail, cases: Vec::new(), facture: None, affectation: None })
    }

    /// LE JOUR `j`, TEL QU'IL S'ECRIT : un lieu vide, un detail fait de blancs ne sont pas dits, ses cases une fois
    /// chacune ; ni quantite, ni heures, ni lieu, ni detail, ni case, ni facture, ni palier : nu.
    fn rangee(mut j: JourDeLigne) -> DateDeLigne {
        j.lieu = j.lieu.filter(|l| !l.is_empty());
        j.detail = j.detail.filter(|d| !d.trim().is_empty());
        j.cases.sort();
        j.cases.dedup();
        match j {
            JourDeLigne { jour, quantite: None, heures: None, lieu: None, detail: None, ref cases, facture: None, affectation: None } if cases.is_empty() => DateDeLigne::Nue(jour),
            j => DateDeLigne::Detaillee(j),
        }
    }

    /// Ce que le jour dit, tout entier (une date nue ne dit que son jour).
    pub fn ce_qu_il_dit(&self) -> JourDeLigne {
        match self {
            DateDeLigne::Detaillee(d) => d.clone(),
            DateDeLigne::Nue(jour) => JourDeLigne { jour: *jour, quantite: None, heures: None, lieu: None, detail: None, cases: Vec::new(), facture: None, affectation: None },
        }
    }

    /// Les heures par unite que le jour dit (`JourDeLigne::heures`) ; `None` : il n'en dit pas.
    pub fn heures(&self) -> Option<HeuresParUnite> {
        match self {
            DateDeLigne::Detaillee(d) => d.heures,
            DateDeLigne::Nue(_) => None,
        }
    }

    /// La meme date, disant les heures par unite `h` (`None` : plus aucune), le reste garde.
    pub fn aux_heures(&self, h: Option<HeuresParUnite>) -> DateDeLigne {
        DateDeLigne::rangee(JourDeLigne { heures: h, ..self.ce_qu_il_dit() })
    }

    /// Les cases que le jour coche (`JourDeLigne::cases`) ; aucune : une date nue, ou qui n'en dit pas.
    pub fn cases(&self) -> &[CaseCochee] {
        match self {
            DateDeLigne::Detaillee(d) => &d.cases,
            DateDeLigne::Nue(_) => &[],
        }
    }

    /// La facture que le jour dit, par unite (`JourDeLigne::facture`) ; `None` : aucune.
    pub fn facture(&self) -> Option<MontantUnitaire> {
        match self {
            DateDeLigne::Detaillee(d) => d.facture,
            DateDeLigne::Nue(_) => None,
        }
    }

    /// La meme date, disant la facture `f` (`None` : aucune), le reste garde.
    pub fn avec_la_facture(&self, f: Option<MontantUnitaire>) -> DateDeLigne {
        DateDeLigne::rangee(JourDeLigne { facture: f, ..self.ce_qu_il_dit() })
    }

    /// Le jour coche-t-il `case` ?
    pub fn coche(&self, case: CaseCochee) -> bool {
        self.cases().contains(&case)
    }

    /// La meme date, cochant aussi `cases` (une ligne de repas ecrite avant que ses cases se cochent jour par jour :
    /// les siennes valent pour chacun de ses jours, `LigneDonnee::ranger`).
    fn cochant(&self, cases: &[CaseCochee]) -> DateDeLigne {
        let toutes = self.cases().iter().chain(cases).copied().collect();
        DateDeLigne::rangee(JourDeLigne { cases: toutes, ..self.ce_qu_il_dit() })
    }

    /// La meme date, sans les cases que `garde` ne garde pas.
    fn ne_cochant_que(&self, garde: &[CaseCochee]) -> DateDeLigne {
        let gardees = self.cases().iter().filter(|k| garde.contains(k)).copied().collect();
        DateDeLigne::rangee(JourDeLigne { cases: gardees, ..self.ce_qu_il_dit() })
    }

    /// La meme date, portant la quantite `q` (`None` : plus aucune), le reste garde.
    pub fn portant(&self, q: Option<QuantiteDeLigne>) -> DateDeLigne {
        DateDeLigne::rangee(JourDeLigne { quantite: q, ..self.ce_qu_il_dit() })
    }

    /// La meme date sans son detail : ce que la paie et les declarations en voient (`LignePaie::sans_le_detail`). Ses
    /// cases restent : la paie les lit (`crate::amplitude`).
    fn sans_le_detail(&self) -> DateDeLigne {
        DateDeLigne::rangee(JourDeLigne { detail: None, ..self.ce_qu_il_dit() })
    }
}

/// UNE CASE COCHEE, sur une ligne (ses `cases`, `Frais::cases`) ou sur un de ses jours (`JourDeLigne::cases`), le meme
/// type aux deux endroits : la nuit est a Paris ou en petite
/// couronne ; le salarie est contraint de prendre son repas au restaurant (`crate::frais_au_dela`) ; sur une journee a
/// l'etranger, la compagnie a paye elle-meme l'hotel, le repas de midi, le repas du soir, chacun des jours de la ligne
/// (arrete du 3 juillet 2006, art. 2 : « logé gratuitement », « nourri à l'un des repas du midi ou du soir » ;
/// `droit::missions::Gratuites`, `crate::journees_a_l_etranger`) ; l'amplitude d'un jour a passe celle que la convention
/// fixe (`droit::clauses::AmplitudeJournaliere` : 3090, annexe IV, art. 3.3.1), et le moteur majore les heures de ce
/// jour au-dela de celles qu'elle fixe (`crate::amplitude`). Les cases qu'un jour coche, et elles seules, sont celles
/// que sa rubrique se coche jour par jour (`cases_du_jour`) ; les autres tombent (`LignePaie::jours_tenus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseCochee {
    Paris,
    Restaurant,
    Loge,
    MidiOffert,
    SoirOffert,
    Amplitude,
}

impl CaseCochee {
    /// Sa cle, telle que la ligne, le jour et l'ecran l'ecrivent.
    pub fn cle(self) -> &'static str {
        match self {
            CaseCochee::Paris => "paris",
            CaseCochee::Restaurant => "restaurant",
            CaseCochee::Loge => "loge",
            CaseCochee::MidiOffert => "midi_offert",
            CaseCochee::SoirOffert => "soir_offert",
            CaseCochee::Amplitude => "amplitude",
        }
    }

    /// Ce que l'ecran en dit. La colonne de l'amplitude prend, elle, le titre que la convention lui donne.
    pub fn libelle(self) -> &'static str {
        match self {
            CaseCochee::Paris => "Paris ou petite couronne",
            CaseCochee::Restaurant => "contraint d'aller au restaurant",
            CaseCochee::Loge => "hôtel payé par la compagnie",
            CaseCochee::MidiOffert => "repas de midi payé par la compagnie",
            CaseCochee::SoirOffert => "repas du soir payé par la compagnie",
            CaseCochee::Amplitude => "amplitude dépassée",
        }
    }
}

/// UNE CASE COCHEE TELLE QU'ELLE S'ECRIVAIT : les cases d'aujourd'hui (`CaseCochee`), et le « justificatif conservé »
/// qu'un jour ou une ligne de frais cochait avant que la facture se tape (`JourDeLigne::facture`). Il se lit et ne dit
/// rien (`cases_lues`) : il ne disait pas le montant de la facture, que le calcul compare a la limite ; le premier
/// enregistrement l'efface.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum CaseCocheeEcrite {
    Justificatif,
    #[serde(untagged)]
    Case(CaseCochee),
}

/// LES CASES COCHEES D'UN JOUR OU D'UNE LIGNE, telles qu'elles s'ecrivent (`CaseCocheeEcrite`) : l'ancien justificatif tombe.
fn cases_lues<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<CaseCochee>, D::Error> {
    let ecrites: Vec<CaseCocheeEcrite> = Deserialize::deserialize(d)?;
    Ok(ecrites
        .into_iter()
        .filter_map(|c| match c {
            CaseCocheeEcrite::Justificatif => None,
            CaseCocheeEcrite::Case(k) => Some(k),
        })
        .collect())
}

/// LES CASES QU'UN FRAIS DE LA RUBRIQUE `code` SE COCHE JOUR PAR JOUR, dans son « Détail » (maquettes validees par
/// Leandre le 02/12/2026 : une case par jour) : le repas (« Au restaurant »), dont la limite et ce qui la depasse se
/// comptent par repas (arrete du 4 septembre 2025, art. 3, 1° et 3° ; BOSS, Frais professionnels, § 240-270,
/// `crate::frais_au_dela`) ; la nuitee et la double residence (« Paris ou petite couronne »), dont la limite est par jour
/// (art. 5, I, 1° : « par jour ») ; la journee a l'etranger (« Logé », « Nourri le midi », « Nourri le soir »), dont la
/// limite est celle de chaque jour, reduite de ce que la compagnie a paye ce jour-la (arrete du 3 juillet 2006, art. 2,
/// `crate::journees_a_l_etranger`). Un autre frais n'a pas de case.
pub fn frais_coches_par_jour(code: &RegleDeRubrique) -> &'static [CaseCochee] {
    if *code == crate::REPAS {
        &[CaseCochee::Restaurant]
    } else if crate::a_un_lieu(code) {
        &[CaseCochee::Paris]
    } else if *code == crate::JOURNEE_A_L_ETRANGER {
        &[CaseCochee::Loge, CaseCochee::MidiOffert, CaseCochee::SoirOffert]
    } else {
        &[]
    }
}

/// UN FRAIS DE LA RUBRIQUE `code` PREND-IL LA FACTURE DE CHAQUE JOUR (`JourDeLigne::facture`), dans son « Détail » : le
/// repas, la nuitee et la double residence, la journee a l'etranger, la restauration sur le lieu de travail et
/// l'indemnite d'installation (`crate::a_une_limite`), ceux dont ce qui depasse la limite s'exonere sur justificatif
/// (BOSS, Frais professionnels, § 120 et § 270). La limite se compte par repas ou par jour (arrete du 4 septembre 2025,
/// art. 3, 5 et 8) : la facture est celle de ce repas ou de ce jour-la, par unite, qui se compare a sa limite.
pub fn prend_la_facture(code: &RegleDeRubrique) -> bool {
    *code == crate::REPAS || crate::a_un_lieu(code) || *code == crate::JOURNEE_A_L_ETRANGER || crate::a_une_limite(code)
}

/// LES CASES QU'UN JOUR D'UNE LIGNE DE LA RUBRIQUE `r` PEUT COCHER (`JourDeLigne::cases`) : celles d'un frais qui se
/// coche jour par jour (`frais_coches_par_jour`), l'amplitude d'une ligne d'heures de travail ; aucune ailleurs. Une
/// rubrique qui se coche jour par jour ajoute ici sa case.
pub fn cases_du_jour(r: &droit::catalogue::Rubrique) -> &'static [CaseCochee] {
    match frais_coches_par_jour(&r.regle()) {
        [] if paie_des_heures_de_travail(r) => &[CaseCochee::Amplitude],
        frais => frais,
    }
}

/// UNE LIGNE EN UNITES : quantite x taux (`saisie` : `quantite`, `taux`), ses jours, ou elle se joue. Une case pas encore
/// remplie est `null`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unites {
    pub rubrique: CodeDeRubrique,
    pub quantite: Option<QuantiteDeLigne>,
    #[serde(with = "texte_option")]
    pub taux: Option<MontantUnitaire>,
    pub lieu: Option<String>,
    /// Ses jours du mois.
    pub dates: Vec<DateDeLigne>,
    /// Ses jours des mois suivants.
    pub planning: Vec<DateDeLigne>,
}

/// UNE LIGNE EN UNITES QUI DIT SES HEURES par unite (`saisie` : `quantite`, `taux`, `heures` ; `QuantiteDeLigne::heures`).
/// Ou elles se disent, une seule regle le tient (`UnitesEtHeures::tenue`) : jour par jour (`JourDeLigne::heures`) sur une
/// ligne qui se compte jour par jour et a des jours du mois, la ligne portant celles qu'ils font
/// (`UnitesEtHeures::heures_de_ses_jours`) ; sur elle seule ailleurs ; jamais sur un jour d'un mois suivant. Elle se lit
/// et s'ecrit par sa forme ecrite (`UnitesEtHeuresEcrites`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "UnitesEtHeuresEcrites", into = "UnitesEtHeuresEcrites")]
pub struct UnitesEtHeures {
    pub rubrique: CodeDeRubrique,
    pub quantite: Option<QuantiteDeLigne>,
    #[serde(with = "texte_option")]
    pub taux: Option<MontantUnitaire>,
    #[serde(with = "texte_option")]
    pub heures: Option<HeuresParUnite>,
    pub lieu: Option<String>,
    pub dates: Vec<DateDeLigne>,
    pub planning: Vec<DateDeLigne>,
}

/// UNE LIGNE QUI DIT SES HEURES TELLE QU'ELLE S'ECRIT : ses heures sur elle, sauf celles que ses jours du mois font, qui
/// se refont (`UnitesEtHeures::heures_ecrites`). Telle qu'elle s'ecrivait avant que ses jours disent les leurs : ses
/// heures sur elle seule, qui valaient pour chaque unite de chacun de ses jours ; elle se lit telle, car seule sa
/// rubrique dit si elles vont a ses jours : elles s'y portent la ou elle se lit (`stock::Objet::vue`,
/// `UnitesEtHeures::tenue`), et le premier enregistrement l'ecrit dans la forme d'aujourd'hui. Un jour d'un mois
/// suivant ne porte pas d'heures : celles qu'il ecrivait ne se lisent pas.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitesEtHeuresEcrites {
    rubrique: CodeDeRubrique,
    quantite: Option<QuantiteDeLigne>,
    #[serde(with = "texte_option")]
    taux: Option<MontantUnitaire>,
    #[serde(default, with = "texte_option", skip_serializing_if = "Option::is_none")]
    heures: Option<HeuresParUnite>,
    lieu: Option<String>,
    dates: Vec<DateDeLigne>,
    planning: Vec<DateDeLigne>,
}

impl From<UnitesEtHeuresEcrites> for UnitesEtHeures {
    fn from(l: UnitesEtHeuresEcrites) -> UnitesEtHeures {
        let planning = l.planning.iter().map(|d| d.aux_heures(None)).collect();
        UnitesEtHeures { rubrique: l.rubrique, quantite: l.quantite, taux: l.taux, heures: l.heures, lieu: l.lieu, dates: l.dates, planning }
    }
}

impl From<UnitesEtHeures> for UnitesEtHeuresEcrites {
    fn from(x: UnitesEtHeures) -> UnitesEtHeuresEcrites {
        let heures = x.heures_ecrites();
        UnitesEtHeuresEcrites { rubrique: x.rubrique, quantite: x.quantite, taux: x.taux, heures, lieu: x.lieu, dates: x.dates, planning: x.planning }
    }
}

/// Deux lignes qui s'ecrivent pareil sont les memes : les heures que ses jours font (`heures_de_ses_jours`) sont sur la
/// ligne calculee, et pas sur la meme relue du fichier.
impl PartialEq for UnitesEtHeures {
    fn eq(&self, autre: &UnitesEtHeures) -> bool {
        UnitesEtHeuresEcrites::from(self.clone()) == UnitesEtHeuresEcrites::from(autre.clone())
    }
}

impl UnitesEtHeures {
    /// SES HEURES SE DISENT-ELLES JOUR PAR JOUR, dans le « Détail » (`par_jour` : sa rubrique se compte jour par jour,
    /// `QuantiteDeLigne::se_compte_par_jour`) ? Oui quand elle a des jours du mois ; sinon (une semaine, un mois, une ligne
    /// qui n'a pas encore de jour du mois) elles se disent sur elle, en tête de son « Détail ». La seule place des heures
    /// (`tenue`, `LignePaie::heures_au_detail`).
    pub fn heures_jour_par_jour(&self, par_jour: bool) -> bool {
        par_jour && !self.dates.is_empty()
    }

    /// SES HEURES TENUES, a la seule place que leur donne `heures_jour_par_jour` (`par_jour` : sa rubrique se compte jour
    /// par jour), celle ou la route les montre (`LignePaie::heures_au_detail`), ses jours ranges au mois ou sa carte vit.
    /// Elles ne se comparent a rien d'autre qu'elle-meme : la ligne telle qu'on la donne suffit.
    /// - un jour d'un mois suivant (son planning) n'en porte jamais : elles se saisissent quand son mois vient, sur la
    ///   ligne qui l'y reprend (`crate::lignes_du_planning`) ;
    /// - une ligne qui ne se compte pas jour par jour (une semaine, un mois) les dit sur elle seule, en tete de son
    ///   « Détail » ; ses jours n'en disent pas (celles qu'ils diraient tombent, comme le detail d'un jour quand on change
    ///   de rubrique). Une ligne qui n'en dit pas prend celles que ses jours disent tous ;
    /// - une ligne qui n'a pas de jour du mois les dit en tete de son « Détail » ;
    /// - une ligne qui a des jours du mois les dit jour par jour, dans la colonne « Heures » de son « Détail » : ses
    ///   heures sont celles que font ses jours (`heures_de_ses_jours`), un jour sans heures reste vide. Quand aucun de ses
    ///   jours n'en dit, celles que la ligne dit vont a chacun : la tete d'une ligne qui n'avait pas de jour du mois,
    ///   quand on en coche le premier ; une ligne ecrite avant que ses jours disent les leurs (`UnitesEtHeuresEcrites`).
    ///   Des heures que la ligne dit autres que celles d'un de ses jours ne se tiennent pas : la porte les refuse
    ///   (`LignePaie::heures_saisies`).
    ///
    /// Rien ne s'y refuse : la lecture d'une carte et la reprise d'une ligne au mois suivant s'y tiennent.
    pub fn tenue(mut self, par_jour: bool) -> R<UnitesEtHeures> {
        for d in self.planning.iter_mut().filter(|d| d.heures().is_some()) {
            *d = d.aux_heures(None);
        }
        if !par_jour {
            self.heures = self.heures.or_else(|| memes_heures(&self.dates));
            for d in self.dates.iter_mut().filter(|d| d.heures().is_some()) {
                *d = d.aux_heures(None);
            }
            return Ok(self);
        }
        if !self.heures_jour_par_jour(par_jour) {
            return Ok(self);
        }
        if let Some(h) = self.heures {
            if self.dates.iter().all(|d| d.heures().is_none()) {
                for d in self.dates.iter_mut() {
                    *d = d.aux_heures(Some(h));
                }
            }
        }
        self.heures = self.heures_de_ses_jours()?;
        Ok(self)
    }

    /// LE PREMIER DE SES JOURS DU MOIS QUI DIT D'AUTRES HEURES QUE CELLES QUE LA LIGNE DIT, et les siennes ; `None` : la
    /// ligne n'en dit pas, ou elles sont celles de chacun de ses jours du mois qui en dit (`LignePaie::heures_saisies`).
    fn jour_qui_dit_d_autres_heures(&self) -> Option<(Jour, HeuresParUnite, HeuresParUnite)> {
        let h = self.heures?;
        self.dates.iter().find_map(|d| d.heures().filter(|x| *x != h).map(|x| (d.jour(), x, h)))
    }

    /// LES HEURES PAR UNITE QUE FONT SES JOURS DU MOIS : les heures de chacun (sa quantite, `quantites_de_ses_jours`, x ses
    /// heures par unite), sur la quantite de tous (`QuantiteDeLigne::partage` : 1 service de 4 h et 1 de 3 h, 3,5 h le
    /// service), exactes, sans arrondi en chemin (3 services de 3,333 h : 3,333 h) ; un jour qui ne dit pas de quantite ne
    /// compte aucune unite, comme dans la quantite de la ligne (`LignePaie::jours_tenus`). Quand aucune quantite ne les
    /// pese (`pesee`), celles qu'ils disent tous (`memes_heures`). `None` : un jour du mois qui compte une quantite sans
    /// heures (sa case est vide), une quantite nulle, ou des jours sans quantite qui disent des heures differentes.
    pub fn heures_de_ses_jours(&self) -> R<Option<HeuresParUnite>> {
        let quantites = quantites_de_ses_jours(self.quantite, &self.dates);
        if !quantites.iter().any(Option::is_some) {
            return Ok(memes_heures(&self.dates));
        }
        Ok(self.heures_pesees(quantites))
    }

    /// Les heures par unite de ses jours, pesees par leurs quantites `quantites`.
    fn heures_pesees(&self, quantites: Vec<Option<QuantiteDeLigne>>) -> Option<HeuresParUnite> {
        let mut quantite: Option<QuantiteDeLigne> = None;
        let mut heures = Heures::ZERO;
        for (d, q) in self.dates.iter().zip(quantites) {
            let Some(q) = q else { continue };
            let h = d.heures()?;
            heures += q.fois(h);
            quantite = Some(match quantite {
                None => q,
                Some(s) => s.plus(q)?,
            });
        }
        quantite?.partage(heures)
    }

    /// SES HEURES TELLES QU'ELLE LES ECRIT, et que la page les renvoie (`LignePaie::donnee`) : les siennes, sauf quand ses
    /// jours du mois disent les leurs : elles sont alors a leur seule place, la colonne « Heures » de son « Détail », et
    /// se refont la ou la ligne se lit (`tenue`, `heures_de_ses_jours`). Des heures que ses jours ne disent pas (une
    /// semaine, une ligne sans jour du mois, une ligne ecrite avant que ses jours disent les leurs) s'ecrivent : ce sont
    /// celles que les jours d'un mois suivant prennent quand la ligne y est reprise (`crate::lignes_du_planning`).
    pub fn heures_ecrites(&self) -> Option<HeuresParUnite> {
        if self.dates.iter().chain(&self.planning).any(|d| d.heures().is_some()) {
            None
        } else {
            self.heures
        }
    }
}

/// LES HEURES PAR UNITE QUE DISENT TOUS LES JOURS `jours` qui en disent, quand ils en disent une seule (une ligne sans
/// quantite) ; `None` : aucun n'en dit, ou ils en disent de differentes.
fn memes_heures<'a>(jours: impl IntoIterator<Item = &'a DateDeLigne>) -> Option<HeuresParUnite> {
    let mut dites = jours.into_iter().filter_map(DateDeLigne::heures);
    let h = dites.next()?;
    dites.all(|x| x == h).then_some(h)
}

/// La somme des quantites `parts`, toutes de la meme unite ; `None` : aucune.
fn somme_des(parts: impl Iterator<Item = Option<QuantiteDeLigne>>) -> Option<QuantiteDeLigne> {
    let mut somme: Option<QuantiteDeLigne> = None;
    for q in parts.flatten() {
        somme = match somme {
            None => Some(q),
            Some(s) => s.plus(q),
        };
    }
    somme
}

/// LA QUANTITE DE CHACUN DES JOURS `dates` D'UNE LIGNE DE QUANTITE `quantite` qui se compte jour par jour, dans l'ordre :
/// quand un jour dit la sienne, celle que chacun dit (un jour qui n'en dit pas est vide) ; sinon, chaque jour porte sa
/// part de la quantite de la ligne, le reste sur les premiers (`QuantiteDeLigne::repartie`) ; aucune sans quantite.
fn quantites_de_ses_jours(quantite: Option<QuantiteDeLigne>, dates: &[DateDeLigne]) -> Vec<Option<QuantiteDeLigne>> {
    let des_jours: Vec<Option<QuantiteDeLigne>> = dates.iter().map(DateDeLigne::quantite).collect();
    if des_jours.iter().any(Option::is_some) {
        return des_jours;
    }
    match quantite {
        Some(q) => q.repartie(socle::compte::Compte::de(dates.iter())).into_iter().map(Some).collect(),
        None => vec![None; dates.len()],
    }
}

/// UNE LIGNE DE FRAIS AU FORFAIT (nature `frais`, `saisie` : `quantite`, `taux`) : son territoire hors de la metropole
/// (`TerritoireHorsMetropole` ; `null` : la metropole), le pays d'une journee a l'etranger, et ses cases cochees. Elle se
/// lit par sa forme ecrite (`FraisEcrit`), qui porte une ligne de repas ecrite avant que ses cases se cochent jour par
/// jour dans la forme d'aujourd'hui.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "FraisEcrit")]
pub struct Frais {
    pub rubrique: CodeDeRubrique,
    pub quantite: Option<QuantiteDeLigne>,
    #[serde(with = "texte_option")]
    pub taux: Option<MontantUnitaire>,
    pub territoire: Option<TerritoireHorsMetropole>,
    /// LE PAYS D'UNE JOURNEE A L'ETRANGER (`FormeSaisie::JourneeALEtranger`), un lieu de la table des missions ; vide tant
    /// qu'il n'est pas choisi. Il ne s'ecrit que choisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pays: Option<droit::missions::LieuDeMission>,
    /// Le palier de l'affectation sur un meme lieu que la compagnie choisit (`PalierDAffectation`, le choix « Même lieu
    /// depuis plus de 3 mois », sous « Avancé ») ; absent : celui de chaque jour (`JourDeLigne::affectation`). Il ne
    /// s'ecrit que choisi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub affectation: Option<PalierDAffectation>,
    /// Les cases cochees de la ligne, qui valent pour chacun de ses jours. Un repas coche les siennes jour par jour
    /// (`frais_coches_par_jour`, `JourDeLigne::cases`) : un repas n'en porte ici que sans jour.
    pub cases: Vec<CaseCochee>,
    /// UNE CLE GARDEE, QUI N'EST PAS UNE CASE (`FormeSaisie::gardees`) : le lieu qu'une ligne de frais disait. Rien ne le
    /// lit (un frais ne fait aucun jour du contrat ; le lieu qui change la limite d'un repas ou d'une nuitee est son
    /// territoire) ; une ligne ecrite le porte, et elle se relit telle quelle.
    pub lieu: Option<String>,
    pub dates: Vec<DateDeLigne>,
    pub planning: Vec<DateDeLigne>,
    /// Ce que le moteur pose sur elle pour l'ecran ; rien ne s'ecrit.
    #[serde(skip)]
    pub marques: Marques,
}

/// UNE LIGNE DE FRAIS TELLE QU'ELLE S'ECRIT, et telle qu'une ligne de repas ecrite avant s'ecrivait : ses cases sur elle,
/// qui valaient pour chacun de ses jours. Elle se lit dans la forme d'aujourd'hui (`Frais`), ces cases portees sur
/// chacun de ses jours, ceux du mois et ceux d'apres (`frais_coches_par_jour`) ; une ligne sans jour les garde. Le
/// premier enregistrement l'ecrit dans cette forme.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FraisEcrit {
    rubrique: CodeDeRubrique,
    quantite: Option<QuantiteDeLigne>,
    #[serde(with = "texte_option")]
    taux: Option<MontantUnitaire>,
    territoire: Option<TerritoireHorsMetropole>,
    #[serde(default)]
    pays: Option<droit::missions::LieuDeMission>,
    #[serde(default)]
    affectation: Option<PalierDAffectation>,
    #[serde(deserialize_with = "cases_lues")]
    cases: Vec<CaseCochee>,
    lieu: Option<String>,
    dates: Vec<DateDeLigne>,
    planning: Vec<DateDeLigne>,
}

impl From<FraisEcrit> for Frais {
    fn from(f: FraisEcrit) -> Frais {
        // Une ligne ecrite dans l'ancienne forme est d'avant les copies de rubriques : son code est sa regle. Une ligne
        // d'une copie s'ecrit dans la forme d'aujourd'hui, ou ce qui suit ne change rien.
        let regle = Regles::d_avant_les_copies().de(&f.rubrique);
        let du_jour = frais_coches_par_jour(&regle);
        let (mut dates, mut planning, mut cases) = (f.dates, f.planning, f.cases);
        // L'indemnite kilometrique n'a pas de jours (`FormeSaisie::FraisAuBareme`) : ceux qu'une ligne ecrite avant porte ne
        // servent plus ; le moteur date son bareme et son vehicule au dernier jour du mois (`crate::kilometres_au_bareme`).
        if regle == crate::INDEMNITE_KILOMETRIQUE {
            dates.clear();
            planning.clear();
        }
        let a_porter: Vec<CaseCochee> = cases.iter().filter(|k| du_jour.contains(k)).copied().collect();
        if !a_porter.is_empty() && !(dates.is_empty() && planning.is_empty()) {
            for d in dates.iter_mut().chain(planning.iter_mut()) {
                *d = d.cochant(&a_porter);
            }
            cases.retain(|k| !du_jour.contains(k));
        }
        Frais {
            rubrique: f.rubrique,
            quantite: f.quantite,
            taux: f.taux,
            territoire: f.territoire,
            pays: f.pays,
            affectation: f.affectation,
            cases,
            lieu: f.lieu,
            dates,
            planning,
            marques: Marques::default(),
        }
    }
}

impl Frais {
    /// LE TAUX QUE LE CALCUL A PRIS pour elle : celui de la carte, ou de la convention quand la carte le laisse vide,
    /// avant ce qu'une limite en a separe (`Marques::taux_saisi`). La facture qui le couvre justifie tout ce que la
    /// ligne paie.
    pub fn taux_pris(&self) -> Option<MontantUnitaire> {
        self.marques.taux_saisi.or(self.taux)
    }

    /// La case `case` est-elle cochee sur la ligne ?
    pub fn cochee(&self, case: CaseCochee) -> bool {
        self.cases.contains(&case)
    }

    /// La case `case` est-elle cochee le jour `d` de la ligne : par lui, ou par la ligne, pour chacun de ses jours ?
    pub fn cochee_le(&self, case: CaseCochee, d: &DateDeLigne) -> bool {
        d.coche(case) || self.cochee(case)
    }

    /// La case `case` est-elle cochee par la ligne, ou par un de ses jours du mois (`dates`, ceux que le calcul compte et
    /// que le « Détail » montre ; un jour d'un mois suivant se compte dans le sien) ?
    pub fn cochee_un_jour(&self, case: CaseCochee) -> bool {
        self.cochee(case) || self.dates.iter().any(|d| d.coche(case))
    }

    /// LA MEME FACTURE `f` SUR CHACUN DE SES JOURS DU MOIS (`None` : aucune ; `JourDeLigne::facture`).
    pub fn facture_partout(&mut self, f: Option<MontantUnitaire>) {
        for d in self.dates.iter_mut() {
            *d = d.avec_la_facture(f);
        }
    }

    /// Un de ses jours du mois dit-il sa facture ?
    pub fn facture_un_jour(&self) -> bool {
        self.dates.iter().any(|d| d.facture().is_some())
    }
}

/// UN TERRITOIRE HORS DE LA METROPOLE qu'une ligne de nuitee ou de repas dit (le choix « Hors métropole », sous
/// « Avancé » ; absent : la metropole) : un territoire de `frais_hors_metropole` du bareme (`dom`, `pacifique`,
/// `monaco`), ou les Terres australes et antarctiques (`taaf`), ou aucun forfait ne vaut. Le choix les propose apres la
/// metropole, dans cet ordre (`TOUS`), chacun dit par `dit`. Il s'ecrit par sa cle et se lit a la porte par elle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum TerritoireHorsMetropole {
    Dom,
    Pacifique,
    Taaf,
    Monaco,
}

impl TerritoireHorsMetropole {
    pub const TOUS: [TerritoireHorsMetropole; 4] = [TerritoireHorsMetropole::Dom, TerritoireHorsMetropole::Pacifique, TerritoireHorsMetropole::Taaf, TerritoireHorsMetropole::Monaco];

    /// Sa cle : celle du bareme (`frais_hors_metropole`), ou `taaf`.
    pub fn texte(self) -> &'static str {
        match self {
            TerritoireHorsMetropole::Dom => "dom",
            TerritoireHorsMetropole::Pacifique => "pacifique",
            TerritoireHorsMetropole::Taaf => "taaf",
            TerritoireHorsMetropole::Monaco => "monaco",
        }
    }

    /// Ce que le choix « Lieu » en dit.
    pub fn dit(self) -> &'static str {
        match self {
            TerritoireHorsMetropole::Dom => "Outre-mer : Antilles, Guyane, Réunion, Mayotte, Saint-Pierre-et-Miquelon, Saint-Barthélemy, Saint-Martin",
            TerritoireHorsMetropole::Pacifique => "Outre-mer : Nouvelle-Calédonie, Wallis-et-Futuna, Polynésie française",
            TerritoireHorsMetropole::Taaf => "Outre-mer : Terres australes et antarctiques françaises",
            TerritoireHorsMetropole::Monaco => "Monaco",
        }
    }
}

impl From<TerritoireHorsMetropole> for String {
    fn from(t: TerritoireHorsMetropole) -> String {
        t.texte().to_string()
    }
}

impl TryFrom<String> for TerritoireHorsMetropole {
    type Error = Echec;
    fn try_from(texte: String) -> R<TerritoireHorsMetropole> {
        TerritoireHorsMetropole::TOUS
            .into_iter()
            .find(|t| t.texte() == texte)
            .ok_or_else(|| socle::refus!("« {} » n'est pas un territoire hors de la métropole : dom, pacifique, taaf ou monaco.", texte))
    }
}

socle::noms_fermes! {
    /// LE PALIER D'UNE AFFECTATION SUR UN MEME LIEU DE TRAVAIL (arrete du 4 septembre 2025, art. 5, II,
    /// `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/legifrance-arrete-frais-professionnels-20250904-20261130.txt`
    /// l. 163-177) : la limite d'une indemnite de grand deplacement (repas et logement, en metropole, outre-mer et a
    /// l'etranger, art. 5, I) est entiere les trois premiers mois sur un meme lieu, « de façon continue ou discontinue » ;
    /// 85 % au-dela et jusqu'au 24e mois ; 70 % au-dela et jusqu'au 60e ; au-dela du 60e, aucune deduction d'un forfait
    /// (l. 176-177 : « L'employeur ne peut bénéficier de la déduction pour les périodes d'affectation au-delà du
    /// soixantième mois ») : seuls les frais reels justifies s'exonerent (BOSS, Frais professionnels, § 120,
    /// `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt` ; la facture de chaque jour, `JourDeLigne::facture`). Ce que choisit le choix « Durée sur ce lieu » d'une ligne de frais (absent : le moteur
    /// le compte), dans cet ordre (`TOUTES`), chacun son code et ce qu'il dit (`dit`).
    PalierDAffectation, "Durée sur ce lieu" {
        TroisPremiersMois = "trois_premiers_mois",
        JusquAuVingtQuatriemeMois = "du_4e_au_24e_mois",
        JusquAuSoixantiemeMois = "du_25e_au_60e_mois",
        AuDelaDuSoixantiemeMois = "au_dela_du_60e_mois",
    }
}

impl PalierDAffectation {
    /// La part de la limite qu'il garde (`droit::regles::AffectationSurUnLieu`) ; `None` pour les premiers mois (la limite
    /// entiere, sans arrondi) ; apres la seconde baisse, rien.
    pub fn part(self) -> R<Option<Taux>> {
        let regle = &droit::regles::regles()?.affectation_sur_un_lieu;
        Ok(match self {
            PalierDAffectation::TroisPremiersMois => None,
            PalierDAffectation::JusquAuVingtQuatriemeMois => Some(regle.premiere_baisse.part),
            PalierDAffectation::JusquAuSoixantiemeMois => Some(regle.seconde_baisse.part),
            PalierDAffectation::AuDelaDuSoixantiemeMois => Some(Taux::ZERO),
        })
    }

    /// LE PALIER DU `mois`-IEME MOIS sur un meme lieu.
    pub fn du_mois(mois: Duree<EnMois>) -> R<PalierDAffectation> {
        let regle = &droit::regles::regles()?.affectation_sur_un_lieu;
        Ok(if !regle.premiere_baisse.depuis.retient(mois) {
            PalierDAffectation::TroisPremiersMois
        } else if regle.premiere_baisse.jusqu_a.retient(mois) {
            PalierDAffectation::JusquAuVingtQuatriemeMois
        } else if mois <= regle.seconde_baisse.jusqu_au.duree() {
            PalierDAffectation::JusquAuSoixantiemeMois
        } else {
            PalierDAffectation::AuDelaDuSoixantiemeMois
        })
    }

    /// CE QUE LA PERSONNE LIT DE LUI : ses mois, et la part de la limite qu'il garde.
    pub fn dit(self) -> R<String> {
        let regle = &droit::regles::regles()?.affectation_sur_un_lieu;
        let (a, b, c) = (regle.premiere_baisse.depuis.nombre(), regle.seconde_baisse.depuis.nombre(), regle.seconde_baisse.jusqu_au);
        Ok(match self {
            PalierDAffectation::TroisPremiersMois => format!("Moins de {}", a),
            PalierDAffectation::JusquAuVingtQuatriemeMois => format!("Du {} au {} mois (limite à {} %)", Rang::apres(a), Rang::dernier_de(b), socle::texte::virgule(regle.premiere_baisse.part)),
            PalierDAffectation::JusquAuSoixantiemeMois => format!("Du {} au {} mois (limite à {} %)", Rang::apres(b), c, socle::texte::virgule(regle.seconde_baisse.part)),
            PalierDAffectation::AuDelaDuSoixantiemeMois => format!("Au-delà du {} mois", c),
        })
    }

    /// LA LIMITE `limite` (celle du I) A CE PALIER : entiere les premiers mois ; sinon sa part, « arrondi[e] à la dizaine de
    /// centimes d'euro la plus proche » (art. 5, II).
    pub fn limite(self, limite: MontantUnitaire) -> R<MontantUnitaire> {
        Ok(match self.part()? {
            None => limite,
            Some(p) => droit::regles::regles()?.arrondis.grand_deplacement.a.de(limite * p.en_coefficient()).au_centime(),
        })
    }

    /// La meme, pour une limite d'un jour en euros (l'indemnite de mission a l'etranger).
    pub fn limite_du_jour(self, limite: Montant) -> R<Montant> {
        Ok(match self.part()? {
            None => limite,
            Some(p) => droit::regles::regles()?.arrondis.grand_deplacement.a.de(limite * p.en_coefficient()).au_centime(),
        })
    }
}

/// UNE LIGNE EN POURCENTAGE (`saisie` : `base`, `taux_majoration`) : sa base, en euros, et son pourcentage ; elle se
/// paie en quantite (la base) et taux (le pourcentage sur cent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnPourcentage {
    pub rubrique: CodeDeRubrique,
    #[serde(with = "texte_option")]
    pub base: Option<Montant>,
    #[serde(with = "texte_option")]
    pub taux_majoration: Option<Taux>,
}

/// UNE LIGNE AU MONTANT (`saisie` : `montant` : une prime, un acompte, une indemnite, un defraiement au reel) : une fois
/// son montant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuMontant {
    pub rubrique: CodeDeRubrique,
    #[serde(with = "texte_option")]
    pub montant: Option<Montant>,
}

/// UN AVANTAGE EN NATURE (`saisie` : `montant`, `genre`) : son montant, et son genre (S21.G00.54.001,
/// `droit::catalogue::code_54` ; `null` : celui de la rubrique).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AvantageEnNature {
    pub rubrique: CodeDeRubrique,
    #[serde(with = "texte_option")]
    pub montant: Option<Montant>,
    pub genre: Option<AutreElementDeRevenuBrut>,
}

/// UN RAPPEL DE SALAIRE (`saisie` : `mois_rappele`, `montant` ; maquette validee par Leandre le 03/12/2026, « Rappel de
/// salaire », la case « Mois rappelé » a la place des jours, ni quantite ni taux) : ce qu'il verse, et le mois de la paie
/// anterieure qu'il corrige. Le BOSS le rattache a ce mois : « si l'élément de rémunération est un rappel de salaire ou
/// vise à corriger une erreur sur une paie antérieure, il rattache cet élément de rémunération à la période d'emploi
/// faisant l'objet du rappel ou de la correction » (assiette generale, § 920, `atelier/reference/sources/boss/
/// boss-assiette-generale-20260801.txt`, l. 1229-1231). Les mois qu'il peut corriger : `crate::paies::mois_rappelables`.
/// Il se saisit et se verse avec la paie du mois ou il est sur la carte ; ses cotisations sont celles du mois qu'il
/// corrige (`rappel::RappelCotise`).
///
/// Rappel de salaire : le salaire versé ce mois pour corriger la paie d'un mois d'avant de l'engagement : son mois
/// rappelé, choisi parmi ceux qu'il a payés ici ou que l'import a lus, `paies::mois_rappelables`, et son montant, plus
/// grand que zéro, `StrictementPositif<Montant>` ; saisi sur la carte du mois du versement, il se verse avec la paie de
/// ce mois, son brut, ses nets et son prélèvement à la source compris ; BOSS, assiette générale, § 920.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RappelDeSalaire {
    pub rubrique: CodeDeRubrique,
    pub mois_rappele: Option<MoisRappele>,
    /// Ce qu'il verse au salarie : plus que zero (Leandre, 03/12/2026 : « Quand on met un montant, on ne peut pas mettre
    /// un montant négatif ») ; reprendre un trop-percu n'est pas un rappel. Le calcul le lit en montant (`montant_verse`).
    #[serde(with = "texte_option_positif")]
    pub montant: Option<StrictementPositif<Montant>>,
}

impl RappelDeSalaire {
    /// Ce qu'il verse, en montant : la seule lecture de sa case `montant`.
    pub fn montant_verse(&self) -> Option<Montant> {
        self.montant.map(StrictementPositif::grandeur)
    }
}

/// LE MOIS QU'UN RAPPEL DE SALAIRE CORRIGE, ET LE CONTRAT QU'IL CORRIGE (`RappelDeSalaire::mois_rappele`) : le mois, et le
/// numero du contrat rappele (S21.G00.40.009) quand la ligne le dit. Un rappel se saisit dans le mois ou il se verse, et
/// corrige un mois passe d'un contrat du salarie, fini compris (Leandre, 03/12/2026 : « Il se fait dans un mois en cours,
/// puisqu'il doit être déclaré par la DSN. Et à l'intérieur, on a les mois passés, puisque c'est un rappel de paye ») ;
/// un rappel qui ne dit pas son contrat vise celui de la carte qui le porte (`contrat_vise`). Ecrit `AAAA-MM`, ou
/// `AAAA-MM:<numero>` : une ligne ecrite sans numero se lit telle qu'elle est.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MoisRappele {
    pub mois: Mois,
    pub contrat: Option<crate::numeros::NumeroContrat>,
}

impl MoisRappele {
    /// Le contrat que le rappel corrige : celui qu'il dit, sinon `de_la_carte`, celui de la carte qui le porte.
    pub fn contrat_vise<'a>(&'a self, de_la_carte: Option<&'a crate::numeros::NumeroContrat>) -> Option<&'a crate::numeros::NumeroContrat> {
        self.contrat.as_ref().or(de_la_carte)
    }
}

impl std::fmt::Display for MoisRappele {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.contrat {
            Some(n) => write!(f, "{}:{}", self.mois, n),
            None => write!(f, "{}", self.mois),
        }
    }
}

impl Serialize for MoisRappele {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for MoisRappele {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<MoisRappele, D::Error> {
        let texte = String::deserialize(d)?;
        let (m, n) = match texte.split_once(':') {
            Some((m, n)) => (m, Some(n)),
            None => (texte.as_str(), None),
        };
        let mois = Mois::deserialize(serde::de::value::StrDeserializer::<serde::de::value::Error>::new(m)).map_err(serde::de::Error::custom)?;
        let contrat = n.map(crate::numeros::NumeroContrat::lire).transpose().map_err(|e| serde::de::Error::custom(e.phrase))?;
        Ok(MoisRappele { mois, contrat })
    }
}

/// UNE LIGNE QUE LE MOTEUR COMPOSE : ce qu'elle paie (sa quantite et son taux, dans l'unite de sa rubrique), ses heures
/// par unite quand elle en dit, ce qu'elle dit d'elle-meme sur le bulletin (`calcul::LigneBrut::precision`), ses jours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composee {
    pub rubrique: CodeDeRubrique,
    pub paiement: PaiementDeLigne,
    #[serde(with = "texte_option")]
    pub heures: Option<HeuresParUnite>,
    /// LE TAUX QUE CETTE PAIE DONNE A SES HEURES MAJOREES, quand leur prix est celui de tous les engagements du jour
    /// (`droit::semaine::CeQuiEstDu::Majoration`) ; il ne s'ecrit que s'il en differe.
    #[serde(default, with = "texte_option", skip_serializing_if = "Option::is_none")]
    pub a_son_taux: Option<Par<Montant, Heures>>,
    pub precision: Option<String>,
    /// LE LIBELLE QUE LA COMPAGNIE A SAISI pour la ligne (`saisie::Prime::libelle`) : il la nomme a la place de celui de
    /// sa rubrique ; vide, celui de sa rubrique. Il ne s'ecrit que s'il est dit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelle: Option<String>,
    pub dates: Vec<DateDeLigne>,
}

/// LA RETENUE D'UN ARRET DE TRAVAIL (`imprevus::lignes_du_mois`) : ses heures d'absence au taux horaire ; elle tombe du
/// calcul du mois sans l'absence (`maintien::au_net`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetenueArret {
    pub rubrique: CodeDeRubrique,
    pub paiement: PaiementDeLigne,
}

/// UNE INDEMNITE JOURNALIERE SUBROGEE (`maintien::lignes`) : ses jours a son taux, aucune heure (S21.G00.53 : les heures
/// de l'absence restent celles de sa retenue) ; la nette dit l'assiette du prelevement a la source qu'elle reverse
/// (`Assiette::IjSubrogeesAssiettePas`). Elle tombe d'un calcul sans indemnite (`maintien::au_net`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndemniteJournaliere {
    pub rubrique: CodeDeRubrique,
    #[serde(with = "texte")]
    pub jours: Jours,
    #[serde(with = "texte")]
    pub taux: Par<Montant, Jours>,
    #[serde(with = "texte_option")]
    pub assiette_pas: Option<Montant>,
}

/// LE MAINTIEN DU SALAIRE (`maintien::lignes`) : une somme, pas des heures de travail. Garanti en net, il porte ce qu'il
/// faut pour le reconstituer (`maintien::au_net`), qui ne s'ecrit pas : le calcul le remplace par son montant
/// (`maintien::avec_le_montant`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Maintien {
    pub rubrique: CodeDeRubrique,
    pub paiement: PaiementDeLigne,
    #[serde(skip)]
    pub reconstitution: Option<Box<crate::maintien::Reconstitution>>,
}

/// UNE MENTION (une rubrique de nature `mention`, `saisie` : `quantite`, `jours`) : une quantite dans l'unite de sa
/// rubrique, que le bulletin dit en nombre du mois, sous le libelle de sa rubrique, parce qu'un texte le veut (la
/// `source` de sa rubrique), et ses jours. Elle n'a ni taux ni montant :
/// elle ne paie rien, et rien de ce qui se calcule d'un montant ne la voit. L'engagement la range a part de ses lignes
/// payees (`Engagement::mentions`) : ni le brut, ni une cotisation, ni la DSN, ni les Conges Spectacles, ni les droits ne
/// la lisent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mention {
    pub rubrique: CodeDeRubrique,
    pub quantite: Option<QuantiteDeLigne>,
    pub dates: Vec<DateDeLigne>,
    pub planning: Vec<DateDeLigne>,
}

/// UNE MAJORATION D'HEURES (`saisie` : `quantite`, `taux_majoration`, `jours`, d'une rubrique en heures) : des heures deja
/// travaillees, que la ligne d'heures de l'engagement paie deja, majorees d'un pourcentage du taux horaire de cette ligne
/// (le texte qui fonde la majoration est la `source` de sa rubrique). Le
/// taux horaire n'est pas une case (Leandre, 29/11/2026 : « c'est le 15 € qu'on peut pas toucher puisque ça parle des
/// lignes déjà payées ») : il se lit des lignes d'heures de la carte (`LigneDHeures`), et les suit quand elles changent.
/// Quand elles n'ont qu'un taux, `majore` est vide : elle majore celui-la. Quand elles en ont plusieurs, `majore` est le
/// taux horaire qu'elle majore, choisi parmi les leurs (`taux_des_heures`) : une ligne se designe par son taux, jamais
/// par son rang, qui change quand une ligne d'avant se retire. L'engagement la compose en ligne payee, heures x taux
/// horaire x pourcentage (`PaiementDeLigne::HeuresMajorees`, `crate::Engagement::nouveau`). Comme une mention, elle dit
/// ce qui s'est fait dans le mois : pas de planning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MajorationDHeures {
    pub rubrique: CodeDeRubrique,
    pub quantite: Option<QuantiteDeLigne>,
    #[serde(with = "texte_option")]
    pub taux_majoration: Option<Taux>,
    #[serde(with = "texte_option")]
    pub majore: Option<Par<Montant, Heures>>,
    pub dates: Vec<DateDeLigne>,
    pub planning: Vec<DateDeLigne>,
}

/// UNE LIGNE D'HEURES D'UNE CARTE, celle qu'une majoration d'heures peut majorer (`lignes_d_heures`) : une ligne de travail
/// payee a l'heure (une rubrique de nature `salaire`, en heures, dont les heures ne sont pas deja comptees), le libelle de
/// sa rubrique et son taux horaire quand sa case le dit.
#[derive(Debug, Clone, PartialEq)]
pub struct LigneDHeures {
    pub libelle: String,
    pub taux: Option<Par<Montant, Heures>>,
}

/// UNE RUBRIQUE QUI PAIE DES HEURES DE TRAVAIL : un salaire, a l'heure, dont les heures ne sont pas deja comptees, et qui
/// paie des heures effectuees, pas un salaire maintenu (`retabli`). Les majorations d'heures (`lignes_d_heures`) et la case
/// d'amplitude d'un jour (`CaseCochee::Amplitude`) ne visent qu'elle.
pub fn paie_des_heures_de_travail(r: &droit::catalogue::Rubrique) -> bool {
    r.nature == droit::catalogue::NatureDeRubrique::Salaire && r.unite == Unite::Heure && !r.heures_deja_comptees && !r.retabli
}

/// UNE RUBRIQUE DONT LES HEURES COMPTENT DANS LA SEMAINE, pour ses heures supplementaires : un salaire a l'heure, ou au service, qui
/// dit les heures de chacun. Le cachet, un forfait, n'y en a pas.
pub fn compte_dans_la_semaine(r: &droit::catalogue::Rubrique) -> bool {
    paie_des_heures_de_travail(r) || r.nature == droit::catalogue::NatureDeRubrique::Salaire && r.unite == Unite::Service && !r.heures_deja_comptees && !r.retabli
}

/// La ligne d'heures (`LigneDHeures`) qu'est la ligne `l`, de rubrique `r` ; `None` : elle n'en est pas une.
fn ligne_d_heures(l: &LignePaie, r: &droit::catalogue::Rubrique) -> Option<LigneDHeures> {
    // Une ligne qui paie a l'unite : sa case du taux, ou ce que le moteur a compose.
    let taux = match (l.taux_saisi(), l) {
        (Some(case), _) => case.and_then(|c| r.unite.prix(c)).and_then(ParUnite::par_heure),
        (None, LignePaie::Composee(c)) => c.paiement.par_heure(),
        (None, _) => return None,
    };
    paie_des_heures_de_travail(r).then(|| LigneDHeures { libelle: r.libelle.clone(), taux })
}

/// CE QUE LES LIGNES `lignes` D'UNE CARTE (chacune avec sa rubrique) PAIENT DANS LE TAUX HORAIRE DE SES HEURES EN PLUS, hors
/// du salaire de ses heures (`droit::heures_en_plus::PrimesDuTravail`) : ses primes du travail, ses avantages en
/// nature, ses majorations de nuit au taux qu'elles majorent. Une ligne dont une case est vide ne paie rien encore : sa
/// carte la demande.
pub(crate) fn primes_du_travail(lignes: &[(&LignePaie, &droit::catalogue::Rubrique)]) -> R<droit::heures_en_plus::PrimesDuTravail> {
    let heures: Vec<LigneDHeures> = lignes.iter().filter_map(|(l, r)| ligne_d_heures(l, r)).collect();
    let mut primes = droit::heures_en_plus::PrimesDuTravail::AUCUNE;
    for (l, r) in lignes {
        primes.ajouter(r, || {
            let montant = match l {
                LignePaie::MajorationDHeures(m) => m.payee(&heures).ok().and_then(|p| p.montant_dit()),
                LignePaie::Composee(c) => Some(c.paiement.montant()),
                autre => autre.montant_dit(),
            };
            montant.into_iter().sum()
        })?;
    }
    Ok(primes)
}

/// LES LIGNES D'HEURES DES LIGNES `lignes` D'UNE CARTE (`LigneDHeures`), leurs rubriques lues au jour `jour`.
pub fn lignes_d_heures(catalogues: &droit::catalogue::Catalogues, lignes: &[LignePaie], jour: &Jour) -> R<Vec<LigneDHeures>> {
    let mut out = Vec::new();
    for l in lignes {
        out.extend(ligne_d_heures(l, &catalogues.rubrique(l.rubrique(), jour)?));
    }
    Ok(out)
}

/// LES TAUX HORAIRES DES LIGNES D'HEURES `heures`, chacun une fois, dans l'ordre des lignes : ce qu'une majoration peut
/// majorer (`MajorationDHeures::majore`, la liste fermee de ses choix).
pub fn taux_des_heures(heures: &[LigneDHeures]) -> Vec<Par<Montant, Heures>> {
    let mut out: Vec<Par<Montant, Heures>> = Vec::new();
    for t in heures.iter().filter_map(|h| h.taux) {
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// LA LIGNE D'HEURES QUE MAJORE UNE MAJORATION QUI ECRIT `majore` (`MajorationDHeures::majore`), parmi `heures`
/// (`lignes_d_heures`), et le taux horaire qu'elle majore : la premiere ligne a ce taux ; sans taux ecrit, la premiere
/// ligne, quand toutes ont le meme. `Err` : ce qui manque, la phrase qui le dit sur elle (le taux ecrit n'est plus celui
/// d'aucune ligne d'heures ; aucune ligne d'heures ; une ligne d'heures sans taux ; plusieurs taux).
pub fn ligne_majoree(heures: &[LigneDHeures], majore: Option<Par<Montant, Heures>>) -> Result<(&LigneDHeures, Par<Montant, Heures>), String> {
    // Le taux ecrit ne designe que parmi plusieurs taux : quand les lignes d'heures n'en ont plus qu'un, il n'y a rien a
    // choisir, et la majoration suit celui-la (`taux_a_choisir`).
    if let Some(t) = majore.filter(|_| taux_des_heures(heures).len() > 1) {
        return heures
            .iter()
            .find(|h| h.taux == Some(t))
            .map(|h| (h, t))
            .ok_or_else(|| format!("la ligne d'heures à {} n'est plus sur la carte : choisissez le taux majoré.", socle::texte::euros_du_taux(t)));
    }
    let Some(premiere) = heures.first() else {
        return Err("sans ligne d'heures sur la carte, la majoration ne se calcule pas : ajoutez la ligne d'heures qu'elle majore.".to_string());
    };
    if let Some(sans) = heures.iter().find(|h| h.taux.is_none()) {
        return Err(format!("saisissez le taux de la ligne « {} » qu'elle majore.", sans.libelle));
    }
    match taux_des_heures(heures).as_slice() {
        [t] => Ok((premiere, *t)),
        _ => Err("les lignes d'heures ont plusieurs taux : choisissez le taux majoré.".to_string()),
    }
}

/// LA MAJORATION CHOISIT-ELLE SON TAUX parmi ceux des lignes d'heures `heures` ? Quand elles en ont plusieurs, et
/// seulement alors : avec un seul taux, celui qu'elle aurait ecrit avant ne designe plus rien (`ligne_majoree`).
pub fn taux_a_choisir(heures: &[LigneDHeures]) -> bool {
    taux_des_heures(heures).len() > 1
}

impl MajorationDHeures {
    /// LA LIGNE PAYEE QU'ELLE DEVIENT, parmi les lignes d'heures `heures` de sa carte : ses heures au taux horaire qu'elle
    /// majore (`ligne_majoree`), a son pourcentage (`PaiementDeLigne::HeuresMajorees`). `Err` : ce qui manque, sa phrase.
    pub fn payee(&self, heures: &[LigneDHeures]) -> Result<LignePaie, String> {
        let Some(QuantiteDeLigne::Heures(h)) = self.quantite else {
            return Err("saisissez ses heures.".to_string());
        };
        let Some(pourcentage) = self.taux_majoration else {
            return Err("saisissez son pourcentage.".to_string());
        };
        let (_, taux) = ligne_majoree(heures, self.majore)?;
        let paiement = PaiementDeLigne::HeuresMajorees(h, taux, pourcentage.en_coefficient());
        Ok(LignePaie::Composee(Composee { rubrique: self.rubrique.clone(), paiement, heures: None, a_son_taux: None, precision: None, libelle: None, dates: self.dates.clone() }))
    }
}

impl Mention {
    /// Sa forme canonique (`LignePaie::canon`).
    pub fn canon(&self) -> Mention {
        let jours = self.dates.iter().map(|d| d.portant(d.quantite().map(QuantiteDeLigne::sans_zero))).collect();
        Mention { quantite: self.quantite.map(QuantiteDeLigne::sans_zero), dates: jours, ..self.clone() }
    }

    /// CE QUE LE BULLETIN DIT D'UNE MENTION de la rubrique `libelle`, sa quantite du mois `q` : le libelle, puis la quantite et son unite (« … : 3 h »).
    pub fn dite(libelle: &str, q: QuantiteDeLigne) -> String {
        let q = q.au_centieme();
        let dite = match q {
            QuantiteDeLigne::Heures(_) => format!("{} h", q.dit()),
            autre => format!("{} {}", autre.dit(), autre.unite_dite()),
        };
        format!("{} : {}", libelle, dite)
    }
}

/// UNE LIGNE DE PAIE, sa forme dite (`forme`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "forme", rename_all = "snake_case", deny_unknown_fields)]
pub enum LignePaie {
    Mention(Mention),
    MajorationDHeures(MajorationDHeures),
    Unites(Unites),
    UnitesEtHeures(UnitesEtHeures),
    Frais(Frais),
    Pourcentage(EnPourcentage),
    Montant(AuMontant),
    AvantageEnNature(AvantageEnNature),
    Rappel(RappelDeSalaire),
    Composee(Composee),
    RetenueArret(RetenueArret),
    IndemniteJournaliere(IndemniteJournaliere),
    Maintien(Maintien),
}

/// CE QUE LE MOTEUR POSE SUR UNE LIGNE DE FRAIS CALCULEE, pour l'ecran (`frais_au_dela`) : son rang parmi les lignes de
/// la carte, les cases qui ont lieu d'etre et leur aide, le taux saisi avant que sa part au-dela de la limite s'en
/// detache, et l'aide de la ligne.
/// Elles ne s'ecrivent pas avec la ligne ; l'affiche d'une carte en saisie les garde avec sa paie
/// (`crate::affiches`), qu'elle rend telle que son calcul l'a faite.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marques {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rang: Option<RangDeLigne>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<CaseCochee>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aides: BTreeMap<CaseCochee, AideCitee>,
    /// L'AIDE DE LA FACTURE DE CHAQUE JOUR (`JourDeLigne::facture`), quand la ligne l'appelle : un de ses jours depasse sa
    /// limite, ou en dit une (`crate::frais_au_dela`). `None` : sa colonne n'a pas lieu d'etre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facture: Option<AideCitee>,
    /// LA PART DE SON MONTANT QUI ENTRE DANS LE BRUT, au-dessus de sa limite et de ses factures (`crate::frais_au_dela`) :
    /// le survol de son montant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dans_le_brut: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "texte_option")]
    pub taux_saisi: Option<MontantUnitaire>,
    /// CE QUE LA LIGNE DIT D'ELLE-MEME, une aide pour la remplir (son taux au tarif de la convention, la limite
    /// d'exoneration, ce qui entre dans le brut, la case qui l'eviterait), et sa textes quand elle dit une regle (`AideCitee`) : l'aide de la ligne, pas un avertissement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aide: Option<Aide>,
}

/// L'AIDE D'UNE LIGNE, sous son « i » (`Marques::aide`, `crate::aide_de_la_rubrique`) : citee (`AideCitee`), quand un
/// texte la fonde ; seule sinon, ce qu'elle demande ou dit pour remplir (`aide`) et ses passages a lire (`lire`).
///
/// L'aide d'une ligne, sous son « i » : ses deux formes, citée (`engagement::ligne::AideCitee`) quand un texte la
/// fonde, ou seule (ce qu'elle dit, ses passages à lire) ; ce que le moteur pose sur elle
/// (`engagement::ligne::Marques::aide`), celle qu'une rubrique porte toujours (`engagement::aide_de_la_rubrique`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Aide {
    Citee(AideCitee),
    Seule { aide: String, lire: Vec<droit::source::TexteALire> },
}

impl Aide {
    /// Une aide qui ne dit aucune regle : ce que la ligne porte deja, ce qui lui manque.
    pub fn constat(aide: impl Into<String>) -> Aide {
        Aide::Seule { aide: aide.into(), lire: Vec::new() }
    }

    /// Ce qu'elle dit.
    pub fn texte(&self) -> &str {
        match self {
            Aide::Citee(c) => &c.aide,
            Aide::Seule { aide, .. } => aide,
        }
    }

    /// La meme aide, disant `aide` ; sa reference et ses passages a lire gardes.
    pub fn disant(self, aide: String) -> Aide {
        match self {
            Aide::Citee(c) => Aide::Citee(AideCitee { aide, ..c }),
            Aide::Seule { lire, .. } => Aide::Seule { aide, lire },
        }
    }
}

impl From<AideCitee> for Aide {
    fn from(c: AideCitee) -> Aide {
        Aide::Citee(c)
    }
}

/// UNE AIDE ET SA REFERENCE, sous un « i » : ce qu'elle demande ou dit pour remplir (`aide`), puis, dessous, sa reference
/// (`reference` : le texte depose qui la fonde, cite : la convention, son annexe et son article), et ses passages a lire
/// (`lire`). L'aide d'une case (une colonne du « Détail », une cle d'une ligne, une case qu'un frais coche) l'est
/// toujours ; celle d'une ligne l'est quand un texte la fonde (`Aide::Citee`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AideCitee {
    aide: String,
    reference: String,
    lire: Vec<droit::source::TexteALire>,
}

impl AideCitee {
    /// Une aide et ce qui la fonde : les mots de ses textes, et leurs liens.
    pub fn de(aide: impl Into<String>, selon: impl Into<droit::avis::Selon>) -> AideCitee {
        let selon = selon.into();
        AideCitee { aide: aide.into(), reference: selon.mots(), lire: selon.liens() }
    }
}

/// LE RANG D'UNE LIGNE parmi les lignes de sa carte, 0 pour la premiere : ce que la page lit pour la designer (une case
/// d'une ligne de frais, une ligne payee pendant un imprevu, la ligne dont on vise le montant). Il s'ecrit et se lit en
/// nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RangDeLigne(usize);

impl RangDeLigne {
    /// Chaque ligne de la carte (ou ce qui se range comme elles), avec son rang.
    pub fn de_chacun<I: IntoIterator>(liste: I) -> impl Iterator<Item = (RangDeLigne, I::Item)> {
        liste.into_iter().enumerate().map(|(i, x)| (RangDeLigne(i), x))
    }

    /// Celle de ce rang.
    pub fn dans<T>(self, liste: &[T]) -> Option<&T> {
        liste.get(self.0)
    }

    /// Sa place dans une liste de `n` lignes ; `None` : elle n'y est pas.
    pub fn place_parmi(self, n: usize) -> Option<usize> {
        (self.0 < n).then_some(self.0)
    }

    /// Celle de ce rang, a changer.
    pub fn dans_mut<T>(self, liste: &mut [T]) -> Option<&mut T> {
        liste.get_mut(self.0)
    }
}

/// Un nombre d'une ligne : ecrit en texte, son echelle gardee (`ecrit::texte`) ; lu d'un nombre ou d'un texte.
mod texte {
    pub use socle::grandeurs::ecrit::texte::serialize;
    pub use socle::grandeurs::lu::nombre_ou_texte::deserialize;
}

/// `texte`, une case : `null` tant qu'elle n'est pas remplie.
mod texte_option {
    pub use socle::grandeurs::ecrit::texte::option::serialize;
    pub use socle::grandeurs::lu::nombre_ou_texte::option::deserialize;
}

/// `texte_option`, une grandeur plus grande que zero : une autre se refuse a la lecture, en le disant.
mod texte_option_positif {
    use socle::grandeurs::{Grandeur, StrictementPositif};

    pub fn serialize<G: Grandeur, S: serde::Serializer>(g: &Option<StrictementPositif<G>>, s: S) -> Result<S::Ok, S::Error> {
        super::texte_option::serialize(&g.map(StrictementPositif::grandeur), s)
    }

    pub fn deserialize<'de, G: Grandeur, D: serde::Deserializer<'de>>(d: D) -> Result<Option<StrictementPositif<G>>, D::Error> {
        super::texte_option::deserialize::<G, D>(d)?.map(StrictementPositif::lue).transpose().map_err(serde::de::Error::custom)
    }
}

/// LA QUANTITE ET LE TAUX D'UNE LIGNE EN TEXTE, sans leur unite, son echelle gardee (`socle::grandeurs::ecrit::texte`) :
/// une reponse qui les donne a cote de leur rubrique (l'ecran du mois). Chaque grandeur s'ecrit par l'ecriture du socle.
pub mod en_texte {
    use super::{PaiementDeLigne, QuantiteDeLigne, TauxDeLigne};
    use socle::grandeurs::ecrit::texte::serialize as ecrit;

    /// La quantite que le paiement `p` paie ; celle d'une ligne en pourcentage, sa base.
    pub fn quantite<S: serde::Serializer>(p: &PaiementDeLigne, s: S) -> Result<S::Ok, S::Error> {
        match p.quantite_ou_base() {
            Ok(q) => la_quantite(&q, s),
            Err(b) => ecrit(&b, s),
        }
    }

    fn la_quantite<S: serde::Serializer>(q: &QuantiteDeLigne, s: S) -> Result<S::Ok, S::Error> {
        match q {
            QuantiteDeLigne::Heures(g) => ecrit(g, s),
            QuantiteDeLigne::Cachets(g) => ecrit(g, s),
            QuantiteDeLigne::Jours(g) => ecrit(g, s),
            QuantiteDeLigne::Services(g) => ecrit(g, s),
            QuantiteDeLigne::Semaines(g) => ecrit(g, s),
            QuantiteDeLigne::PartDuMois(g) => ecrit(g, s),
            QuantiteDeLigne::Unites(g) => ecrit(g, s),
        }
    }

    pub fn taux<S: serde::Serializer>(t: &TauxDeLigne, s: S) -> Result<S::Ok, S::Error> {
        match t {
            TauxDeLigne::ParUnite(g) => ecrit(&g.dans_sa_case(), s),
            TauxDeLigne::PartDeLaBase(g) => ecrit(g, s),
            // Des heures majorees : le taux horaire de la ligne qu'elles majorent (leur pourcentage est dans leur
            // designation, `calcul::LigneBrut::designation`).
            TauxDeLigne::Majore(g, _) => ecrit(g, s),
        }
    }

    /// Un taux qui peut manquer : `None` s'ecrit `null`.
    pub mod option {
        use super::TauxDeLigne;

        pub fn taux<S: serde::Serializer>(t: &Option<TauxDeLigne>, s: S) -> Result<S::Ok, S::Error> {
            match t {
                Some(t) => super::taux(t, s),
                None => s.serialize_none(),
            }
        }
    }
}

/// Chaque variante de `QuantiteDeLigne`, sa grandeur nommee `$g` : `$e`, du meme type pour toutes.
macro_rules! chaque_quantite {
    ($q:expr, $g:ident => $e:expr) => {
        match $q {
            QuantiteDeLigne::Heures($g) => $e,
            QuantiteDeLigne::Cachets($g) => $e,
            QuantiteDeLigne::Jours($g) => $e,
            QuantiteDeLigne::Services($g) => $e,
            QuantiteDeLigne::Semaines($g) => $e,
            QuantiteDeLigne::PartDuMois($g) => $e,
            QuantiteDeLigne::Unites($g) => $e,
        }
    };
}

/// Chaque variante de `QuantiteDeLigne`, sa grandeur nommee `$g` devenue `$e` (une grandeur de meme nom), dans la meme
/// variante.
macro_rules! chaque_quantite_devient {
    ($q:expr, $g:ident => $e:expr) => {
        match $q {
            QuantiteDeLigne::Heures($g) => QuantiteDeLigne::Heures($e),
            QuantiteDeLigne::Cachets($g) => QuantiteDeLigne::Cachets($e),
            QuantiteDeLigne::Jours($g) => QuantiteDeLigne::Jours($e),
            QuantiteDeLigne::Services($g) => QuantiteDeLigne::Services($e),
            QuantiteDeLigne::Semaines($g) => QuantiteDeLigne::Semaines($e),
            QuantiteDeLigne::PartDuMois($g) => QuantiteDeLigne::PartDuMois($e),
            QuantiteDeLigne::Unites($g) => QuantiteDeLigne::Unites($e),
        }
    };
}

/// LA QUANTITE D'UNE LIGNE DE PAIE, dans l'unite que sa rubrique dit (`droit::catalogue::Unite`) : des heures, des
/// cachets, des jours, des services, des semaines, la part du mois payee (1 pour un mois entier), le compte d'un forfait
/// (3 repas). Une ligne en pourcentage n'en a pas : elle paie une part de sa base (`PaiementDeLigne::Base`). Elle s'ecrit
/// par sa forme : sa grandeur, puis son nombre en texte (`{"cachets": "2"}`) ; une charge peut ecrire son nombre en
/// nombre (`{"cachets": 2}`). La cle de sa forme est celle de son unite (`cle`), dite la seulement. Une ligne saisie la
/// range une fois dans l'unite de sa rubrique (`LigneDonnee::ranger`). Quantite x montant unitaire = montant (`fois`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QuantiteDeLigne {
    Heures(Heures),
    Cachets(socle::grandeurs::Cachets),
    Jours(Jours),
    Services(socle::grandeurs::Services),
    Semaines(socle::grandeurs::Semaines),
    PartDuMois(NombreDeMois),
    Unites(socle::grandeurs::Unites),
}

/// Une grandeur ecrite en texte (`texte`), la valeur de la forme d'une quantite.
struct EnTexte<G>(G);

impl<G: socle::grandeurs::Grandeur> Serialize for EnTexte<G> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        texte::serialize(&self.0, s)
    }
}

impl<'de, G: socle::grandeurs::Grandeur> Deserialize<'de> for EnTexte<G> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<EnTexte<G>, D::Error> {
        texte::deserialize(d).map(EnTexte)
    }
}

impl Serialize for QuantiteDeLigne {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(Some(1))?;
        chaque_quantite!(self, g => m.serialize_entry(self.cle_ecrite(), &EnTexte(*g)))?;
        m.end()
    }
}

impl<'de> Deserialize<'de> for QuantiteDeLigne {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<QuantiteDeLigne, D::Error> {
        struct Visiteur;
        impl<'de> serde::de::Visitor<'de> for Visiteur {
            type Value = QuantiteDeLigne;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("une quantité dans l'unité de sa rubrique, celle que dit `rubriques[].cles` de la route formes-des-rubriques : {\"cachets\": 2} pour un cachet, {\"heures\": \"7\"} pour une heure")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<QuantiteDeLigne, A::Error> {
                use QuantiteDeLigne as Q;
                let Some(cle) = m.next_key::<String>()? else { return Err(serde::de::Error::custom("une quantité dit son unité")) };
                let cle_de = QuantiteDeLigne::cle;
                let q = match Some(cle.as_str()) {
                    c if c == cle_de(Unite::Heure) => Q::Heures(m.next_value::<EnTexte<_>>()?.0),
                    c if c == cle_de(Unite::Cachet) => Q::Cachets(m.next_value::<EnTexte<_>>()?.0),
                    c if c == cle_de(Unite::Jour) => Q::Jours(m.next_value::<EnTexte<_>>()?.0),
                    c if c == cle_de(Unite::Service) => Q::Services(m.next_value::<EnTexte<_>>()?.0),
                    c if c == cle_de(Unite::Semaine) => Q::Semaines(m.next_value::<EnTexte<_>>()?.0),
                    c if c == cle_de(Unite::Mois) => Q::PartDuMois(m.next_value::<EnTexte<_>>()?.0),
                    c if c == cle_de(Unite::Forfait) => Q::Unites(m.next_value::<EnTexte<_>>()?.0),
                    _ => return Err(serde::de::Error::custom(format!("{} n'est pas l'unité d'une quantité", socle::ecriture::json_en_ligne(&cle)))),
                };
                if m.next_key::<String>()?.is_some() {
                    return Err(serde::de::Error::custom("une quantité dit une seule unité"));
                }
                Ok(q)
            }
        }
        d.deserialize_map(Visiteur)
    }
}

impl QuantiteDeLigne {
    /// LA QUANTITE QU'UNE LIGNE D'UN BULLETIN IMPRIME (`q`, un nombre lu de la page), dans l'unite `unite` de la rubrique a
    /// laquelle l'import la rattache : la porte de sa lecture ; `None` : le pourcentage, dont le nombre imprime est une
    /// base (`PaiementDeLigne::imprime`). `Err` : des cachets a virgule, qui ne sont pas un nombre de cachets
    /// (`socle::forme::Nombre::cachets`).
    pub fn imprimee(unite: Unite, q: Nombre) -> Result<Option<QuantiteDeLigne>, String> {
        Ok(Some(match unite {
            Unite::Heure => QuantiteDeLigne::Heures(q.grandeur()),
            Unite::Cachet => QuantiteDeLigne::Cachets(q.cachets()?),
            Unite::Jour => QuantiteDeLigne::Jours(q.grandeur()),
            Unite::Service => QuantiteDeLigne::Services(q.grandeur()),
            Unite::Semaine => QuantiteDeLigne::Semaines(q.grandeur()),
            Unite::Mois => QuantiteDeLigne::PartDuMois(q.grandeur()),
            Unite::Forfait => QuantiteDeLigne::Unites(q.grandeur()),
            Unite::Pourcentage => return Ok(None),
        }))
    }

    /// UNE PAR DATE, `n` dates, sur une ligne de la rubrique `r` : des cachets, des journees ou des services, qui se
    /// comptent ainsi, et un frais dont chaque unite est une nuit ou un jour (la nuitee, la double residence, l'installation, la journee a
    /// l'etranger : `compte_ses_jours`) ; `None` pour une autre (des heures ne se deduisent pas d'un
    /// nombre de jours, ni des repas : un jour en compte un ou deux).
    pub fn par_dates(r: &droit::catalogue::Rubrique, n: socle::compte::Compte) -> R<Option<QuantiteDeLigne>> {
        Ok(match r.unite {
            Unite::Cachet => Some(QuantiteDeLigne::Cachets(socle::grandeurs::Cachets::du_compte(n))),
            Unite::Jour => Some(QuantiteDeLigne::Jours(Jours::du_compte(n))),
            Unite::Service => Some(QuantiteDeLigne::Services(socle::grandeurs::Services::du_compte(n))),
            Unite::Forfait if QuantiteDeLigne::compte_ses_jours(r) => {
                Some(QuantiteDeLigne::Unites(socle::grandeurs::Unites::du_compte(n)))
            }
            Unite::Heure | Unite::Semaine | Unite::Mois | Unite::Forfait | Unite::Pourcentage => None,
        })
    }

    /// SE COMPTE-T-ELLE JOUR PAR JOUR dans l'unite `unite` (des heures, des cachets, des journees, des services, des
    /// unites d'un forfait) : chaque jour d'une telle ligne porte sa part (`JourDeLigne::quantite`). Des semaines, une part
    /// du mois, un pourcentage ne se comptent pas par jour.
    pub fn se_compte_par_jour(unite: Unite) -> bool {
        matches!(unite, Unite::Heure | Unite::Cachet | Unite::Jour | Unite::Service | Unite::Forfait)
    }

    /// ELLE, REPARTIE SUR `n` JOURS (`socle::grandeurs::repartie` : 10 h sur 3 jours, 4 · 3 · 3).
    pub fn repartie(self, n: socle::compte::Compte) -> Vec<QuantiteDeLigne> {
        use QuantiteDeLigne as Q;
        match self {
            Q::Heures(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::Heures).collect(),
            Q::Cachets(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::Cachets).collect(),
            Q::Jours(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::Jours).collect(),
            Q::Services(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::Services).collect(),
            Q::Semaines(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::Semaines).collect(),
            Q::PartDuMois(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::PartDuMois).collect(),
            Q::Unites(g) => socle::grandeurs::repartie(g, n).into_iter().map(Q::Unites).collect(),
        }
    }

    /// UN JOUR COCHE, UN FORFAIT : la quantite d'une ligne de la rubrique `r` est-elle le nombre de ses jours ? Celle d'un
    /// frais dont l'unite est une nuit ou un jour (`crate::UniteDUnFrais::une_par_jour`), que sa limite compte « par jour »
    /// (arrete du 4 septembre 2025, art. 5) : des que des jours sont coches, elle ne se tape pas.
    pub fn compte_ses_jours(r: &droit::catalogue::Rubrique) -> bool {
        crate::unite_d_un_frais(&r.regle()).is_some_and(crate::UniteDUnFrais::une_par_jour)
    }

    /// RIEN, dans l'unite `unite` (une ligne du planning dont aucune date ne compte la quantite, a completer) ; `None` :
    /// le pourcentage, qui n'a pas de quantite.
    pub fn nulle(unite: Unite) -> Option<QuantiteDeLigne> {
        use socle::grandeurs::nulle;
        Some(match unite {
            Unite::Heure => QuantiteDeLigne::Heures(nulle()),
            Unite::Cachet => QuantiteDeLigne::Cachets(nulle()),
            Unite::Jour => QuantiteDeLigne::Jours(nulle()),
            Unite::Service => QuantiteDeLigne::Services(nulle()),
            Unite::Semaine => QuantiteDeLigne::Semaines(nulle()),
            Unite::Mois => QuantiteDeLigne::PartDuMois(nulle()),
            Unite::Forfait => QuantiteDeLigne::Unites(nulle()),
            Unite::Pourcentage => return None,
        })
    }

    /// L'UNITE DE SA RUBRIQUE, que sa grandeur dit.
    pub fn unite(self) -> Unite {
        match self {
            QuantiteDeLigne::Heures(_) => Unite::Heure,
            QuantiteDeLigne::Cachets(_) => Unite::Cachet,
            QuantiteDeLigne::Jours(_) => Unite::Jour,
            QuantiteDeLigne::Services(_) => Unite::Service,
            QuantiteDeLigne::Semaines(_) => Unite::Semaine,
            QuantiteDeLigne::PartDuMois(_) => Unite::Mois,
            QuantiteDeLigne::Unites(_) => Unite::Forfait,
        }
    }

    /// La cle de sa forme (`{"cachets": …}`).
    fn cle_ecrite(self) -> &'static str {
        match self {
            QuantiteDeLigne::Heures(_) => "heures",
            QuantiteDeLigne::Cachets(_) => "cachets",
            QuantiteDeLigne::Jours(_) => "jours",
            QuantiteDeLigne::Services(_) => "services",
            QuantiteDeLigne::Semaines(_) => "semaines",
            QuantiteDeLigne::PartDuMois(_) => "part_du_mois",
            QuantiteDeLigne::Unites(_) => "unites",
        }
    }

    /// LA CLE DE SA FORME dans l'unite `unite` (`{"cachets": …}`) : ce que la page ecrit pour une ligne de cette rubrique
    /// (`routes::ouverture::RubriqueDeLaPage`), ce qu'un refus de la porte cite ; `None` : le pourcentage, qui n'a pas
    /// de quantite.
    pub fn cle(unite: Unite) -> Option<&'static str> {
        QuantiteDeLigne::nulle(unite).map(QuantiteDeLigne::cle_ecrite)
    }

    /// Vaut-elle au moins `autre`, dans la meme unite ? Deux unites ne se comparent pas : non.
    fn au_moins(self, autre: QuantiteDeLigne) -> bool {
        use QuantiteDeLigne as Q;
        match (self, autre) {
            (Q::Heures(a), Q::Heures(b)) => a >= b,
            (Q::Cachets(a), Q::Cachets(b)) => a >= b,
            (Q::Jours(a), Q::Jours(b)) => a >= b,
            (Q::Services(a), Q::Services(b)) => a >= b,
            (Q::Semaines(a), Q::Semaines(b)) => a >= b,
            (Q::PartDuMois(a), Q::PartDuMois(b)) => a >= b,
            (Q::Unites(a), Q::Unites(b)) => a >= b,
            _ => false,
        }
    }

    /// Est-elle negative ?
    pub fn est_negative(self) -> bool {
        chaque_quantite!(self, q => q < socle::grandeurs::nulle())
    }

    /// Sans zero inutile (`socle::grandeurs::sans_zero`) : la forme canonique d'une ligne.
    pub fn sans_zero(self) -> QuantiteDeLigne {
        chaque_quantite_devient!(self, q => sans_zero(q))
    }

    /// AU CENTIEME, la moitie au pair, sans zero inutile (`socle::grandeurs::au_centieme_au_pair`) : ce que la designation
    /// d'une ligne en dit.
    pub fn au_centieme(self) -> QuantiteDeLigne {
        chaque_quantite_devient!(self, q => socle::grandeurs::au_centieme_au_pair(q))
    }

    /// Se dit-elle au pluriel (`socle::texte::au_pluriel` : des deux) ?
    pub fn au_pluriel(self) -> bool {
        chaque_quantite!(self, q => socle::texte::au_pluriel(q))
    }

    /// Est-elle nulle ?
    pub fn est_nul(self) -> bool {
        chaque_quantite!(self, q => q.est_nul())
    }

    /// SON UNITE, ACCORDEE A ELLE (« heures », « cachet » ; au singulier jusqu'a deux exclus, `au_pluriel`) : la
    /// designation d'une ligne (`calcul`), et ce qu'une rangee d'un jour montre sous sa rubrique. Le mois ne prend pas d's.
    pub fn unite_dite(self) -> String {
        let unite = self.unite();
        let s = if self.au_pluriel() && unite != Unite::Mois { "s" } else { "" };
        format!("{}{}", unite, s)
    }

    /// TELLE QU'UNE PHRASE LA DIT, sans son unite (« 151,67 », « 2 »).
    pub fn dit(self) -> String {
        chaque_quantite!(self, q => socle::texte::virgule(q))
    }

    /// LES HEURES QU'ELLE FAIT COMPTER, a `par_unite` heures par unite (`Rubrique::heures_par_unite` : le forfait de sa
    /// rubrique, sinon celles que la ligne dit) : quantite x heures par unite, au centieme d'heure comme la DSN l'ecrit
    /// (14 services de 4 h : 56 h ; un mois de permanent : la part du mois payee x la quotite du contrat). Sans heures par
    /// unite, une quantite d'heures compte ses heures, une autre n'en compte aucune. Le nombre rendu est dans sa forme la
    /// plus courte (`courte`).
    pub fn heures(self, par_unite: Option<HeuresParUnite>) -> Heures {
        use QuantiteDeLigne as Q;
        match (par_unite, self) {
            (Some(p), q) => courte(q.fois(p).au_centieme()),
            (None, Q::Heures(q)) => courte(q),
            (None, _) => courte(Heures::ZERO),
        }
    }

    /// LES HEURES PAR UNITE QU'UN TOTAL `total` FAIT sur cette quantite (8 h sur 2 services, 4 h) ;
    /// `None` : une quantite nulle.
    pub fn partage(self, total: Heures) -> Option<HeuresParUnite> {
        chaque_quantite!(self, q => socle::grandeurs::NonNul::de(q).map(|q| total.par(q).dans_sa_case()))
    }

    /// LE PRIX D'UNE DE SES UNITES, quand elle est payee `total` en tout ; `None` : une quantite nulle.
    pub fn prix_de_chacune(self, total: Montant) -> Option<ParUnite> {
        use QuantiteDeLigne as Q;
        fn chacune<B: socle::grandeurs::Grandeur>(total: Montant, q: B, range: fn(Par<Montant, B>) -> ParUnite) -> Option<ParUnite> {
            socle::grandeurs::NonNul::de(q).map(|q| range(total.par(q)))
        }
        match self {
            Q::Heures(q) => chacune(total, q, ParUnite::Heure),
            Q::Cachets(q) => chacune(total, q, ParUnite::Cachet),
            Q::Jours(q) => chacune(total, q, ParUnite::Jour),
            Q::Services(q) => chacune(total, q, ParUnite::Service),
            Q::Semaines(q) => chacune(total, q, ParUnite::Semaine),
            Q::PartDuMois(q) => chacune(total, q, ParUnite::Mois),
            Q::Unites(q) => chacune(total, q, ParUnite::Forfait),
        }
    }

    /// QUANTITE x HEURES PAR UNITE, exactes (14 services de 4 h : 56 h).
    pub fn fois(self, par_unite: HeuresParUnite) -> Heures {
        chaque_quantite!(self, q => socle::grandeurs::aux_heures_de_sa_case(q, par_unite))
    }

    /// N'EST-ELLE PAS PLUS QUE `o`, dans la meme grandeur (une ligne coupee, `crate::lignes_coupees_a_la_fin`) ? Deux
    /// grandeurs ne se comparent pas : non.
    pub fn pas_plus_que(self, o: QuantiteDeLigne) -> bool {
        use QuantiteDeLigne as Q;
        match (self, o) {
            (Q::Heures(a), Q::Heures(b)) => a <= b,
            (Q::Cachets(a), Q::Cachets(b)) => a <= b,
            (Q::Jours(a), Q::Jours(b)) => a <= b,
            (Q::Services(a), Q::Services(b)) => a <= b,
            (Q::Semaines(a), Q::Semaines(b)) => a <= b,
            (Q::PartDuMois(a), Q::PartDuMois(b)) => a <= b,
            (Q::Unites(a), Q::Unites(b)) => a <= b,
            _ => false,
        }
    }

    /// Deux quantites de la meme grandeur ajoutees (deux lignes de la meme rubrique) ; `None` : deux grandeurs, qui ne
    /// s'ajoutent pas.
    pub fn plus(self, o: QuantiteDeLigne) -> Option<QuantiteDeLigne> {
        use QuantiteDeLigne as Q;
        Some(match (self, o) {
            (Q::Heures(a), Q::Heures(b)) => Q::Heures(a + b),
            (Q::Cachets(a), Q::Cachets(b)) => Q::Cachets(a + b),
            (Q::Jours(a), Q::Jours(b)) => Q::Jours(a + b),
            (Q::Services(a), Q::Services(b)) => Q::Services(a + b),
            (Q::Semaines(a), Q::Semaines(b)) => Q::Semaines(a + b),
            (Q::PartDuMois(a), Q::PartDuMois(b)) => Q::PartDuMois(a + b),
            (Q::Unites(a), Q::Unites(b)) => Q::Unites(a + b),
            _ => return None,
        })
    }
}

/// Les heures d'une ligne qui paie une part de sa base : aucune ; une rubrique en pourcentage qui dirait des heures par
/// unite se refuse.
fn sans_quantite(par_unite: Option<HeuresParUnite>) -> R<Heures> {
    match par_unite {
        Some(_) => Err(socle::refus!(socle::du_logiciel!("Une ligne en pourcentage ne compte pas d'heures par unité."))),
        None => Ok(courte(Heures::ZERO)),
    }
}

/// LE TAUX D'UNE LIGNE DE PAIE : le prix d'une unite de sa quantite (d'une heure, d'un cachet ; le montant d'une ligne au
/// montant, pour sa seule unite), ou, pour une ligne en pourcentage, la part de sa base qu'elle paie (son pourcentage sur
/// cent, un coefficient). Quantite x taux = montant (`PaiementDeLigne::montant`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TauxDeLigne {
    ParUnite(ParUnite),
    PartDeLaBase(Coefficient),
    /// Le taux d'heures majorees : le taux horaire de la ligne d'heures qu'elles majorent, et la part de lui qu'elles
    /// paient en plus (`PaiementDeLigne::HeuresMajorees`).
    Majore(Par<Montant, Heures>, Coefficient),
}

impl TauxDeLigne {
    /// Est-il nul ?
    pub fn est_nul(self) -> bool {
        match self {
            TauxDeLigne::ParUnite(u) => u.est_nul(),
            TauxDeLigne::PartDeLaBase(c) => c.est_nul(),
            TauxDeLigne::Majore(u, c) => u.est_nul() || c.est_nul(),
        }
    }

    /// LE PRIX D'UNE UNITE d'une ligne qui se paie a l'unite (un cachet, une heure, un mois) ; `None` : une ligne en
    /// pourcentage, dont le taux est une part de sa base.
    pub fn par_unite(self) -> Option<ParUnite> {
        match self {
            TauxDeLigne::ParUnite(u) => Some(u),
            TauxDeLigne::PartDeLaBase(_) | TauxDeLigne::Majore(..) => None,
        }
    }

    /// TEL QU'UNE PHRASE LE DIT (un contrat, un avenant) : un montant unitaire en euros, tel qu'il est applique
    /// (« 120,00 € », « 13,7903 € » : `socle::texte::euros_du_taux`), la part d'une ligne en pourcentage en pourcent
    /// (« 10,00 % »), des heures majorees par leur taux horaire et leur pourcentage (« 15,00 € × 15 % » : C. trav.
    /// R. 3243-1, 5°, « le ou les taux appliqués aux heures correspondantes »).
    pub fn dit(self) -> String {
        match self {
            TauxDeLigne::ParUnite(u) => socle::texte::euros_du_taux(u.dans_sa_case()),
            TauxDeLigne::PartDeLaBase(c) => socle::texte::pourcent(c.en_taux()),
            TauxDeLigne::Majore(u, c) => format!("{} × {} %", socle::texte::euros_du_taux(u), socle::texte::virgule(socle::grandeurs::sans_zero(c.en_taux()))),
        }
    }
}

/// CE QUE PAIE UNE LIGNE DE PAIE : sa quantite et son taux, qui vont ensemble, dans l'unite de sa rubrique (`unite`) :
/// une quantite a un montant unitaire, ou, pour une rubrique en pourcentage, une base en euros a la part qu'elle en
/// paie. Quantite x taux = montant (`montant`), toujours. Il s'ecrit par sa forme : sa grandeur, puis
/// sa quantite et son taux en texte (`{"cachets": ["2", "150.00"]}`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PaiementDeLigne {
    Heures(#[serde(with = "texte")] Heures, #[serde(with = "texte")] Par<Montant, Heures>),
    Cachets(#[serde(with = "texte")] socle::grandeurs::Cachets, #[serde(with = "texte")] Par<Montant, socle::grandeurs::Cachets>),
    Jours(#[serde(with = "texte")] Jours, #[serde(with = "texte")] Par<Montant, Jours>),
    Services(#[serde(with = "texte")] socle::grandeurs::Services, #[serde(with = "texte")] Par<Montant, socle::grandeurs::Services>),
    Semaines(#[serde(with = "texte")] socle::grandeurs::Semaines, #[serde(with = "texte")] Par<Montant, socle::grandeurs::Semaines>),
    PartDuMois(#[serde(with = "texte")] NombreDeMois, #[serde(with = "texte")] Par<Montant, NombreDeMois>),
    Unites(#[serde(with = "texte")] socle::grandeurs::Unites, #[serde(with = "texte")] Par<Montant, socle::grandeurs::Unites>),
    Base(#[serde(with = "texte")] Montant, #[serde(with = "texte")] Coefficient),
    /// DES HEURES MAJOREES (`MajorationDHeures`) : leurs heures, le taux horaire de la ligne d'heures qu'elles majorent,
    /// et la part de ce taux qu'elles paient en plus (15 % : 0,15). Heures x taux horaire x part = montant.
    HeuresMajorees(#[serde(with = "texte")] Heures, #[serde(with = "texte")] Par<Montant, Heures>, #[serde(with = "texte")] Coefficient),
}

impl PaiementDeLigne {
    /// CE QU'UNE LIGNE D'UN BULLETIN IMPORTE PAIE, sa quantite `q` et son taux `t` tels que la page les imprime (des
    /// nombres lus, `import::bulletin_lu`), dans l'unite `unite` de la rubrique a laquelle l'import la rattache : la porte
    /// de leur lecture. Le taux d'une rubrique en pourcentage s'imprime en pourcent (un « 10 » : 10 %) : la part de la
    /// base qu'il paie se prend comme le calcul la prend d'une ligne en pourcentage (`Taux::en_coefficient`). `Err` : des
    /// cachets a virgule, qui ne sont pas un nombre de cachets (`socle::forme::Nombre::cachets`).
    pub fn imprime(unite: Unite, q: Nombre, t: Nombre) -> Result<PaiementDeLigne, String> {
        use PaiementDeLigne as P;
        Ok(match unite {
            Unite::Heure => P::Heures(q.grandeur(), t.grandeur()),
            Unite::Cachet => P::Cachets(q.cachets()?, t.grandeur()),
            Unite::Jour => P::Jours(q.grandeur(), t.grandeur()),
            Unite::Service => P::Services(q.grandeur(), t.grandeur()),
            Unite::Semaine => P::Semaines(q.grandeur(), t.grandeur()),
            Unite::Mois => P::PartDuMois(q.grandeur(), t.grandeur()),
            Unite::Forfait => P::Unites(q.grandeur(), t.grandeur()),
            Unite::Pourcentage => P::Base(q.grandeur(), t.grandeur::<Taux>().en_coefficient()),
        })
    }

    /// CE QUE PAIE UNE LIGNE AU MONTANT `montant` (une prime, une indemnite, un avantage en nature), quelle que soit
    /// l'unite `unite` de sa rubrique : une unite a son montant ; dans une rubrique en pourcentage, sa base entiere.
    pub fn une_fois(unite: Unite, montant: Montant) -> PaiementDeLigne {
        use PaiementDeLigne as P;
        /// Une unite a ce montant, que `P` range.
        fn range<B: socle::grandeurs::Grandeur>(montant: Montant, p: fn(B, Par<Montant, B>) -> PaiementDeLigne) -> PaiementDeLigne {
            let une = socle::grandeurs::NonNul::une();
            p(une.grandeur(), montant.par(une))
        }
        match unite {
            Unite::Heure => range(montant, P::Heures),
            Unite::Cachet => range(montant, P::Cachets),
            Unite::Jour => range(montant, P::Jours),
            Unite::Service => range(montant, P::Services),
            Unite::Semaine => range(montant, P::Semaines),
            Unite::Mois => range(montant, P::PartDuMois),
            Unite::Forfait => range(montant, P::Unites),
            Unite::Pourcentage => P::Base(montant, Coefficient::UN),
        }
    }

    /// L'unite de sa rubrique, que sa quantite dit (le pourcentage, pour une base).
    pub fn unite(self) -> Unite {
        match self.quantite_ou_base() {
            Ok(q) => q.unite(),
            Err(_) => Unite::Pourcentage,
        }
    }

    /// Sans zero inutile (`socle::grandeurs::sans_zero`), sa quantite et son taux : la forme canonique d'une ligne, et
    /// celle de la paie ecrite (`calcul::EcritSansZero`).
    pub fn sans_zero(self) -> PaiementDeLigne {
        use PaiementDeLigne as P;
        match self {
            P::Heures(q, u) => P::Heures(sans_zero(q), sans_zero(u)),
            P::Cachets(q, u) => P::Cachets(sans_zero(q), sans_zero(u)),
            P::Jours(q, u) => P::Jours(sans_zero(q), sans_zero(u)),
            P::Services(q, u) => P::Services(sans_zero(q), sans_zero(u)),
            P::Semaines(q, u) => P::Semaines(sans_zero(q), sans_zero(u)),
            P::PartDuMois(q, u) => P::PartDuMois(sans_zero(q), sans_zero(u)),
            P::Unites(q, u) => P::Unites(sans_zero(q), sans_zero(u)),
            P::Base(b, c) => P::Base(sans_zero(b), sans_zero(c)),
            P::HeuresMajorees(q, u, c) => P::HeuresMajorees(sans_zero(q), sans_zero(u), sans_zero(c)),
        }
    }

    /// Dans leur forme la plus courte, une decimale au moins (`socle::grandeurs::courte`), sa quantite et son taux.
    pub fn courte(self) -> PaiementDeLigne {
        use PaiementDeLigne as P;
        match self {
            P::Heures(q, u) => P::Heures(courte(q), courte(u)),
            P::Cachets(q, u) => P::Cachets(courte(q), courte(u)),
            P::Jours(q, u) => P::Jours(courte(q), courte(u)),
            P::Services(q, u) => P::Services(courte(q), courte(u)),
            P::Semaines(q, u) => P::Semaines(courte(q), courte(u)),
            P::PartDuMois(q, u) => P::PartDuMois(courte(q), courte(u)),
            P::Unites(q, u) => P::Unites(courte(q), courte(u)),
            P::Base(b, c) => P::Base(courte(b), courte(c)),
            P::HeuresMajorees(q, u, c) => P::HeuresMajorees(courte(q), courte(u), courte(c)),
        }
    }

    /// LA QUANTITE `q` AU PRIX `case` QUE SA LIGNE DIT, celui d'une unite de cette quantite (une ligne en pourcentage paie une
    /// base, `Base`, et n'a pas de quantite).
    pub fn de(q: QuantiteDeLigne, case: MontantUnitaire) -> PaiementDeLigne {
        use PaiementDeLigne as P;
        use QuantiteDeLigne as Q;
        /// `q` au prix que la case dit, que `P` range.
        fn range<B: socle::grandeurs::Grandeur>(q: B, case: MontantUnitaire, p: fn(B, Par<Montant, B>) -> PaiementDeLigne) -> PaiementDeLigne {
            let (q, prix) = socle::grandeurs::au_prix_de_sa_case(q, case);
            p(q, prix)
        }
        match q {
            Q::Heures(q) => range(q, case, P::Heures),
            Q::Cachets(q) => range(q, case, P::Cachets),
            Q::Jours(q) => range(q, case, P::Jours),
            Q::Services(q) => range(q, case, P::Services),
            Q::Semaines(q) => range(q, case, P::Semaines),
            Q::PartDuMois(q) => range(q, case, P::PartDuMois),
            Q::Unites(q) => range(q, case, P::Unites),
        }
    }

    /// Sa quantite, ou la base en euros d'une ligne en pourcentage, qui n'a pas de quantite.
    pub(crate) fn quantite_ou_base(self) -> Result<QuantiteDeLigne, Montant> {
        Ok(match self {
            PaiementDeLigne::Heures(q, _) => QuantiteDeLigne::Heures(q),
            PaiementDeLigne::Cachets(q, _) => QuantiteDeLigne::Cachets(q),
            PaiementDeLigne::Jours(q, _) => QuantiteDeLigne::Jours(q),
            PaiementDeLigne::Services(q, _) => QuantiteDeLigne::Services(q),
            PaiementDeLigne::Semaines(q, _) => QuantiteDeLigne::Semaines(q),
            PaiementDeLigne::PartDuMois(q, _) => QuantiteDeLigne::PartDuMois(q),
            PaiementDeLigne::Unites(q, _) => QuantiteDeLigne::Unites(q),
            PaiementDeLigne::HeuresMajorees(q, _, _) => QuantiteDeLigne::Heures(q),
            PaiementDeLigne::Base(b, _) => return Err(b),
        })
    }

    /// Sa quantite ; `None` : une ligne en pourcentage, qui paie une part de sa base.
    pub fn quantite(self) -> Option<QuantiteDeLigne> {
        self.quantite_ou_base().ok()
    }

    /// LES HEURES QU'IL FAIT COMPTER, a `par_unite` heures par unite (`QuantiteDeLigne::heures`) ; une base n'en compte
    /// aucune.
    pub fn heures(self, par_unite: Option<HeuresParUnite>) -> R<Heures> {
        match self.quantite_ou_base() {
            Ok(q) => Ok(q.heures(par_unite)),
            Err(_) => sans_quantite(par_unite),
        }
    }

    /// SA QUANTITE TELLE QU'UNE PHRASE LA DIT, sans son unite (« 151,67 », « 2 ») ; la base d'une ligne en pourcentage,
    /// en euros (« 1 512,40 € »).
    pub fn quantite_dite(self) -> String {
        match self.quantite_ou_base() {
            Ok(q) => q.dit(),
            Err(b) => socle::texte::euros(b),
        }
    }

    /// Ce que paie une de ses heures ; `None` : elle ne se paie pas a l'heure.
    pub fn par_heure(self) -> Option<Par<Montant, Heures>> {
        match self {
            PaiementDeLigne::Heures(_, u) => Some(u),
            _ => None,
        }
    }

    /// Ce que paie un mois ; `None` : elle ne se paie pas au mois.
    pub fn par_mois(self) -> Option<Par<Montant, NombreDeMois>> {
        match self {
            PaiementDeLigne::PartDuMois(_, u) => Some(u),
            _ => None,
        }
    }

    /// Son taux.
    pub fn taux(self) -> TauxDeLigne {
        match self {
            PaiementDeLigne::Heures(_, u) => TauxDeLigne::ParUnite(ParUnite::Heure(u)),
            PaiementDeLigne::Cachets(_, u) => TauxDeLigne::ParUnite(ParUnite::Cachet(u)),
            PaiementDeLigne::Jours(_, u) => TauxDeLigne::ParUnite(ParUnite::Jour(u)),
            PaiementDeLigne::Services(_, u) => TauxDeLigne::ParUnite(ParUnite::Service(u)),
            PaiementDeLigne::Semaines(_, u) => TauxDeLigne::ParUnite(ParUnite::Semaine(u)),
            PaiementDeLigne::PartDuMois(_, u) => TauxDeLigne::ParUnite(ParUnite::Mois(u)),
            PaiementDeLigne::Unites(_, u) => TauxDeLigne::ParUnite(ParUnite::Forfait(u)),
            PaiementDeLigne::Base(_, c) => TauxDeLigne::PartDeLaBase(c),
            PaiementDeLigne::HeuresMajorees(_, u, c) => TauxDeLigne::Majore(u, c),
        }
    }

    /// Ce qu'elle paie, un montant exact (`Montant::au_centime` le fixe) : quantite x montant unitaire, ou base x la part
    /// qu'une ligne en pourcentage en paie, ou heures x taux horaire x la part majoree.
    pub fn montant(self) -> Montant {
        match self {
            PaiementDeLigne::HeuresMajorees(q, u, c) => (u * q) * c,
            PaiementDeLigne::Heures(q, u) => u * q,
            PaiementDeLigne::Cachets(q, u) => u * q,
            PaiementDeLigne::Jours(q, u) => u * q,
            PaiementDeLigne::Services(q, u) => u * q,
            PaiementDeLigne::Semaines(q, u) => u * q,
            PaiementDeLigne::PartDuMois(q, u) => u * q,
            PaiementDeLigne::Unites(q, u) => u * q,
            PaiementDeLigne::Base(b, c) => b * c,
        }
    }
}

impl LignePaie {
    /// LA LIGNE QUE LE MOTEUR COMPOSE de `rubrique`, `quantite` x `taux`, sans heures, sans precision, sans jour.
    /// UNE LIGNE D'UNE RUBRIQUE DE LA PIECE D'UN SALARIE AU MOIS (`droit::catalogue::RubriqueDuMois`), que seul le calcul
    /// qui tient la cle d'un contrat paye au mois (`droit::natures::AuMois`) compose : sur la paie d'un intermittent, elle
    /// ne compile pas.
    pub fn du_mois(_cle: &droit::natures::AuMois, rubrique: droit::catalogue::RubriqueDuMois, paiement: PaiementDeLigne) -> LignePaie {
        LignePaie::composee(rubrique.code(), paiement)
    }

    /// LE REVERSEMENT DES INDEMNITES JOURNALIERES NETTES d'une compagnie subrogee (`maintien::lignes`) : une rubrique de la
    /// piece d'un salarie au mois (`RubriqueDuMois::IjssNettes`), que seul le calcul qui tient sa cle compose.
    pub fn ij_nettes(_cle: &droit::natures::AuMois, jours: Jours, taux: Par<Montant, Jours>, assiette_pas: Montant) -> LignePaie {
        let rubrique = droit::catalogue::RubriqueDuMois::IjssNettes.code();
        LignePaie::IndemniteJournaliere(IndemniteJournaliere { rubrique, jours, taux, assiette_pas: Some(assiette_pas) })
    }

    /// LA PART `montant` D'UN AVANTAGE EN NATURE DE GENRE `genre` DANS LA FRANCHISE D'UN STAGIAIRE (`stage::lignes_du_mois`) : une
    /// rubrique de la piece d'un salarie au mois (`RubriqueDuMois::AvantageDansLaFranchise`).
    pub fn avantage_dans_la_franchise(_cle: &droit::natures::AuMois, montant: Montant, genre: Option<AutreElementDeRevenuBrut>) -> LignePaie {
        LignePaie::AvantageEnNature(AvantageEnNature { rubrique: droit::catalogue::RubriqueDuMois::AvantageDansLaFranchise.code(), montant: Some(montant), genre })
    }

    /// La ligne de `rubrique` qui paie `paiement` (sa quantite et son taux, dans l'unite de sa rubrique).
    pub fn composee(rubrique: CodeDeRubrique, paiement: PaiementDeLigne) -> LignePaie {
        LignePaie::Composee(Composee { rubrique, paiement, heures: None, a_son_taux: None, precision: None, libelle: None, dates: Vec::new() })
    }

    /// La ligne de `rubrique` qui paie `paiement`, nommee du libelle que la compagnie a saisi (`Composee::libelle`) :
    /// une prime de la carte.
    pub fn composee_nommee(rubrique: CodeDeRubrique, paiement: PaiementDeLigne, libelle: Option<String>) -> LignePaie {
        LignePaie::Composee(Composee { rubrique, paiement, heures: None, a_son_taux: None, precision: None, libelle, dates: Vec::new() })
    }

    /// LA LIGNE QUE LE MOTEUR COMPOSE D'UNE RUBRIQUE EN POURCENTAGE : sa base et son pourcentage (une indemnite de fin de
    /// contrat), dans la forme d'une ligne en pourcentage.
    pub fn en_pourcentage(rubrique: CodeDeRubrique, base: Montant, pourcentage: Taux) -> LignePaie {
        LignePaie::Pourcentage(EnPourcentage { rubrique, base: Some(base), taux_majoration: Some(pourcentage) })
    }

    /// Le code de sa rubrique au catalogue (`droit::catalogue::Catalogues::rubrique`).
    pub fn rubrique(&self) -> &CodeDeRubrique {
        match self {
            LignePaie::Mention(l) => &l.rubrique,
            LignePaie::MajorationDHeures(l) => &l.rubrique,
            LignePaie::Unites(l) => &l.rubrique,
            LignePaie::UnitesEtHeures(l) => &l.rubrique,
            LignePaie::Frais(l) => &l.rubrique,
            LignePaie::Pourcentage(l) => &l.rubrique,
            LignePaie::Montant(l) => &l.rubrique,
            LignePaie::AvantageEnNature(l) => &l.rubrique,
            LignePaie::Rappel(l) => &l.rubrique,
            LignePaie::Composee(l) => &l.rubrique,
            LignePaie::RetenueArret(l) => &l.rubrique,
            LignePaie::IndemniteJournaliere(l) => &l.rubrique,
            LignePaie::Maintien(l) => &l.rubrique,
        }
    }

    /// SA QUANTITE, dans l'unite `unite` de sa rubrique : celle qu'elle dit (rangee dans cette unite a la porte,
    /// `LigneDonnee::ranger`), celle de ce qu'elle paie (une ligne composee, importee, une ligne au montant :
    /// `PaiementDeLigne::une_fois`), ses jours d'indemnites. `None` : la case n'est pas remplie, ou la ligne paie une
    /// part de sa base (une ligne en pourcentage, qui n'a pas de quantite).
    pub fn quantite(&self, unite: Unite) -> Option<QuantiteDeLigne> {
        match self {
            LignePaie::Mention(l) => l.quantite,
            LignePaie::MajorationDHeures(l) => l.quantite,
            LignePaie::Unites(l) => l.quantite,
            LignePaie::UnitesEtHeures(l) => l.quantite,
            LignePaie::Frais(l) => l.quantite,
            LignePaie::Pourcentage(_) => None,
            LignePaie::Montant(_) | LignePaie::AvantageEnNature(_) | LignePaie::Rappel(_) => PaiementDeLigne::une_fois(unite, Montant::ZERO).quantite(),
            LignePaie::Composee(l) => l.paiement.quantite(),
            LignePaie::RetenueArret(l) => l.paiement.quantite(),
            LignePaie::IndemniteJournaliere(l) => Some(QuantiteDeLigne::Jours(l.jours)),
            LignePaie::Maintien(l) => l.paiement.quantite(),
        }
    }

    /// LES HEURES QU'ELLE FAIT COMPTER, dans l'unite `unite` de sa rubrique, a `par_unite` heures par unite
    /// (`QuantiteDeLigne::heures`) ; une ligne qui paie une part de sa base n'en compte aucune. Une case qui n'est pas
    /// remplie se refuse en se nommant.
    pub fn heures_comptees(&self, unite: Unite, par_unite: Option<HeuresParUnite>) -> R<Heures> {
        match self.quantite(unite) {
            Some(q) => Ok(q.heures(par_unite)),
            None => {
                self.base(unite).ok_or_else(|| socle::fichiers::absent("quantite"))?;
                sans_quantite(par_unite)
            }
        }
    }

    /// SA BASE EN EUROS, quand elle paie une part de sa base dans l'unite `unite` de sa rubrique (une ligne en
    /// pourcentage, une ligne au montant d'une rubrique en pourcentage, ce que le moteur ou l'import a pose ainsi) ;
    /// `None` : elle n'en dit pas, ou elle paie une quantite (`quantite`).
    pub fn base(&self, unite: Unite) -> Option<Montant> {
        match self {
            LignePaie::Pourcentage(l) => l.base,
            LignePaie::Montant(AuMontant { montant, .. }) | LignePaie::AvantageEnNature(AvantageEnNature { montant, .. }) => montant.filter(|_| unite == Unite::Pourcentage),
            LignePaie::Rappel(r) => r.montant_verse().filter(|_| unite == Unite::Pourcentage),
            LignePaie::Composee(Composee { paiement, .. }) | LignePaie::RetenueArret(RetenueArret { paiement, .. }) | LignePaie::Maintien(Maintien { paiement, .. }) => paiement.quantite_ou_base().err(),
            LignePaie::Mention(_) | LignePaie::MajorationDHeures(_) | LignePaie::Unites(_) | LignePaie::UnitesEtHeures(_) | LignePaie::Frais(_) | LignePaie::IndemniteJournaliere(_) => None,
        }
    }

    /// SON TAUX (`TauxDeLigne`), dans l'unite de sa quantite, ou `unite`, celle de sa rubrique, quand elle n'en dit pas : le
    /// prix qu'elle dit, la part de sa base qu'une ligne en pourcentage paie, le montant d'une ligne au montant pour sa seule
    /// unite ; `None` : la case n'est pas remplie.
    pub fn taux(&self, unite: Unite) -> Option<TauxDeLigne> {
        let sa_case = |quantite: Option<QuantiteDeLigne>, case: Option<MontantUnitaire>| {
            let unite = match quantite {
                Some(q) => q.unite(),
                None => unite,
            };
            unite.prix(case?).map(TauxDeLigne::ParUnite)
        };
        match self {
            // Le taux horaire d'une majoration est celui de la ligne d'heures qu'elle majore : la ligne seule ne le dit pas
            // (`MajorationDHeures::payee`).
            LignePaie::Mention(_) | LignePaie::MajorationDHeures(_) => None,
            LignePaie::Unites(l) => sa_case(l.quantite, l.taux),
            LignePaie::UnitesEtHeures(l) => sa_case(l.quantite, l.taux),
            LignePaie::Frais(l) => sa_case(l.quantite, l.taux),
            LignePaie::Pourcentage(l) => l.taux_majoration.map(|t| TauxDeLigne::PartDeLaBase(t.en_coefficient())),
            LignePaie::Montant(l) => l.montant.map(|m| PaiementDeLigne::une_fois(unite, m).taux()),
            LignePaie::AvantageEnNature(l) => l.montant.map(|m| PaiementDeLigne::une_fois(unite, m).taux()),
            LignePaie::Rappel(l) => l.montant_verse().map(|m| PaiementDeLigne::une_fois(unite, m).taux()),
            LignePaie::Composee(l) => Some(l.paiement.taux()),
            LignePaie::RetenueArret(l) => Some(l.paiement.taux()),
            LignePaie::IndemniteJournaliere(l) => Some(TauxDeLigne::ParUnite(ParUnite::Jour(l.taux))),
            LignePaie::Maintien(l) => Some(l.paiement.taux()),
        }
    }

    /// LE MONTANT UNITAIRE QU'ELLE DIT dans sa case (une ligne en unites ou de frais : ce que la visee ajuste), vide ou
    /// dit ; `None` : une ligne dont le taux n'est pas une case.
    pub fn taux_saisi(&self) -> Option<Option<MontantUnitaire>> {
        match self {
            LignePaie::Unites(l) => Some(l.taux),
            LignePaie::UnitesEtHeures(l) => Some(l.taux),
            LignePaie::Frais(l) => Some(l.taux),
            _ => None,
        }
    }

    /// Sa case du taux (`taux_saisi`), a changer.
    pub fn taux_saisi_mut(&mut self) -> Option<&mut Option<MontantUnitaire>> {
        match self {
            LignePaie::Unites(l) => Some(&mut l.taux),
            LignePaie::UnitesEtHeures(l) => Some(&mut l.taux),
            LignePaie::Frais(l) => Some(&mut l.taux),
            _ => None,
        }
    }

    /// CE QU'ELLE PAIE, dans l'unite `unite` de sa rubrique : ce que le moteur a compose (dans l'unite de sa rubrique), ce
    /// que l'import a pose en la rattachant, une ligne au montant son montant (`PaiementDeLigne::une_fois`), toute autre sa
    /// quantite (rangee dans l'unite de sa rubrique a la porte) a son taux (`PaiementDeLigne::de`). Une case qui n'est pas
    /// remplie se refuse en se nommant.
    pub fn paiement(&self, unite: Unite) -> R<PaiementDeLigne> {
        match self {
            // Une mention ne paie rien : l'engagement la range a part de ses lignes payees (`Engagement::mentions`), et
            // rien de ce qui se calcule d'un montant ne la lit.
            LignePaie::Mention(l) => Err(socle::refus!(socle::du_logiciel!("La ligne « {} » ne paie rien : elle ne se calcule pas."), l.rubrique)),
            // L'engagement la compose en ligne payee, au taux de la ligne qu'elle majore (`MajorationDHeures::payee`).
            LignePaie::MajorationDHeures(l) => Err(socle::refus!(socle::du_logiciel!("La ligne « {} » se paie au taux de la ligne qu'elle majore, que l'engagement lit."), l.rubrique)),
            LignePaie::Montant(AuMontant { montant, .. }) | LignePaie::AvantageEnNature(AvantageEnNature { montant, .. }) => {
                Ok(PaiementDeLigne::une_fois(unite, montant.ok_or_else(|| socle::fichiers::absent("montant"))?))
            }
            LignePaie::Rappel(r) => Ok(PaiementDeLigne::une_fois(unite, r.montant_verse().ok_or_else(|| socle::fichiers::absent("montant"))?)),
            LignePaie::Composee(Composee { paiement, .. }) | LignePaie::RetenueArret(RetenueArret { paiement, .. }) | LignePaie::Maintien(Maintien { paiement, .. }) => Ok(*paiement),
            LignePaie::IndemniteJournaliere(l) => Ok(PaiementDeLigne::Jours(l.jours, l.taux)),
            LignePaie::Pourcentage(l) => {
                let base = l.base.ok_or_else(|| socle::fichiers::absent("base"))?;
                let taux = l.taux_majoration.ok_or_else(|| socle::fichiers::absent("taux"))?;
                Ok(PaiementDeLigne::Base(base, taux.en_coefficient()))
            }
            LignePaie::Unites(Unites { quantite, taux, .. }) | LignePaie::UnitesEtHeures(UnitesEtHeures { quantite, taux, .. }) | LignePaie::Frais(Frais { quantite, taux, .. }) => {
                let quantite = quantite.ok_or_else(|| socle::fichiers::absent("quantite"))?;
                let taux = taux.ok_or_else(|| socle::fichiers::absent("taux"))?;
                Ok(PaiementDeLigne::de(quantite, taux))
            }
        }
    }

    /// SES HEURES PAR UNITE, quand elle en dit (`QuantiteDeLigne::heures`) ; aucune pour une indemnite journaliere et le
    /// maintien, qui ne sont pas du travail.
    pub fn heures(&self) -> Option<HeuresParUnite> {
        match self {
            LignePaie::UnitesEtHeures(l) => l.heures,
            LignePaie::Composee(l) => l.heures,
            LignePaie::IndemniteJournaliere(_) | LignePaie::Maintien(_) => Some(HeuresParUnite::ZERO),
            LignePaie::Mention(_)
            | LignePaie::MajorationDHeures(_)
            | LignePaie::Unites(_)
            | LignePaie::Frais(_)
            | LignePaie::Pourcentage(_)
            | LignePaie::Montant(_)
            | LignePaie::AvantageEnNature(_)
            | LignePaie::Rappel(_)
            | LignePaie::RetenueArret(_) => None,
        }
    }

    /// Ses jours du mois.
    pub fn dates(&self) -> &[DateDeLigne] {
        match self {
            LignePaie::Mention(l) => &l.dates,
            LignePaie::MajorationDHeures(l) => &l.dates,
            LignePaie::Unites(l) => &l.dates,
            LignePaie::UnitesEtHeures(l) => &l.dates,
            LignePaie::Frais(l) => &l.dates,
            LignePaie::Composee(l) => &l.dates,
            _ => &[],
        }
    }

    /// Ses jours des mois suivants.
    pub fn planning(&self) -> &[DateDeLigne] {
        match self {
            LignePaie::Mention(l) => &l.planning,
            LignePaie::MajorationDHeures(l) => &l.planning,
            LignePaie::Unites(l) => &l.planning,
            LignePaie::UnitesEtHeures(l) => &l.planning,
            LignePaie::Frais(l) => &l.planning,
            _ => &[],
        }
    }

    /// Ses jours du mois et ceux des mois suivants deviennent `dates` et `planning` ; une ligne qui n'a pas de jours n'en
    /// prend pas.
    pub fn avec_les_jours(&self, dates: Vec<DateDeLigne>, planning: Vec<DateDeLigne>) -> LignePaie {
        let mut l = self.clone();
        match &mut l {
            LignePaie::Mention(x) => (x.dates, x.planning) = (dates, planning),
            LignePaie::MajorationDHeures(x) => (x.dates, x.planning) = (dates, planning),
            LignePaie::Unites(x) => (x.dates, x.planning) = (dates, planning),
            LignePaie::UnitesEtHeures(x) => (x.dates, x.planning) = (dates, planning),
            LignePaie::Frais(x) => (x.dates, x.planning) = (dates, planning),
            _ => {}
        }
        l
    }

    /// SES JOURS RANGES PAR MOIS, ceux de `mois` et d'avant en dates, ceux d'apres au planning, quelle que soit la cle qui
    /// les donne (la page les donne en une seule cle : `ranger`) ; une ligne sans jours reste ce qu'elle est.
    pub fn jours_ranges(&self, mois: Mois) -> LignePaie {
        let tous: Vec<DateDeLigne> = self.dates().iter().chain(self.planning()).cloned().collect();
        let (dates, planning): (Vec<DateDeLigne>, Vec<DateDeLigne>) = tous.into_iter().partition(|d| d.jour().mois_civil() <= mois);
        self.avec_les_jours(dates, planning)
    }

    /// SA QUANTITE ET CELLE DE CHACUN DE SES JOURS DU MOIS, TENUES ENSEMBLE (Leandre, 25/11/2026 : « si je mets 3 jours,
    /// 12 heures, il met 4 heures par jour » ; « Si je modifie, c'est la modification qui compte » ; un jour ajoute aux
    /// jours deja la arrive vide) : la ligne de rubrique `r` telle que l'appelant la donne, ses jours deja ranges par mois,
    /// et la quantite qu'il a donnee (`donnee` : `None`, la cle absente ; `Some(None)`, `null`). Elle ne se compare a rien
    /// d'autre qu'elle-meme : renvoyee telle qu'elle s'ecrit, elle ne change pas.
    /// - aucun de ses jours ne dit sa quantite (des dates nues) : sa quantite se repartit sur eux, le reste sur les premiers
    ///   (`QuantiteDeLigne::repartie` : 10 h sur 3 jours, 4 · 3 · 3) ;
    /// - des jours disent la leur, et `donnee` est absente ou leur somme : ses jours comptent, sa quantite est leur somme,
    ///   un jour qui n'en dit pas est vide (5 · 3 · 2 avec 10 reste 5 · 3 · 2 ; 4 · 3 · 3 puis un jour ajoute :
    ///   4 · 3 · 3 · vide, 10) ;
    /// - des jours disent la leur, et `donnee` en differe : elle a ete tapee, elle se repartit sur tous ses jours (5 · 3 · 2
    ///   avec 12 : 4 · 4 · 4) ; ce que disaient ses jours est remplace, et rien ne s'en refuse (on change de rubrique en
    ///   tapant la quantite).
    ///
    /// UNE NUITEE, UNE DOUBLE RESIDENCE, UN JOUR D'INSTALLATION OU UNE JOURNEE A L'ETRANGER PAR JOUR COCHE
    /// (`QuantiteDeLigne::compte_ses_jours`) : sa quantite est le nombre de ses jours, et ne se tape que sans jour coche.
    ///
    /// UN CACHET, UNE JOURNEE OU UN SERVICE PAR JOUR COCHE (un repas se tape, un jour en compte un ou deux) :
    /// sur une ligne dont l'unite se compte une par date (`QuantiteDeLigne::par_dates`, celle qui remplit deja les lignes
    /// du planning, `lignes_du_planning`), la
    /// quantite que personne n'a dite se propose et s'ecrit avec la carte, comme son metier : des dates nues sans quantite
    /// en prennent une par date, et un jour qui n'en dit pas, parmi des jours qui disent la leur, en prend une (16 jours
    /// coches : 16 cachets ; un 17e coche : 17). Aucun texte ne fixe un cachet par jour (l'annexe I de la 3090 ne le dit
    /// qu'au-dela du 50e jour de repetition) : c'est une proposition de saisie, qu'une quantite tapee remplace (la ligne
    /// ou un jour), et le calcul ne lit que la quantite ecrite. Des heures ne se deduisent pas d'un nombre de jours : un
    /// jour ajoute a une ligne d'heures arrive vide, comme dit plus haut.
    ///
    /// Quand ses jours comptent (les deux premiers cas), un jour qui dit sa quantite dans une autre unite que la ligne, sur
    /// une ligne qui ne se compte pas jour par jour, ou un jour d'un mois suivant (il la dit dans la carte de son mois, ou
    /// sa ligne vient, `lignes_du_planning`) se refuse en le nommant.
    ///
    /// Elle s'ecrit sous sa seule forme : des jours dont les quantites sont la repartition de son total ne les disent pas
    /// (`quantites_des_jours` les relit telles), ils ne les disent que quand ils en different (un jour modifie, un jour
    /// vide). Une ligne qui ne se compte pas jour par jour, et un jour d'un mois suivant, ne portent aucune quantite de
    /// jour. Ses heures par unite (le forfait d'un cachet) ne changent pas. Chaque jour garde son lieu et son detail ; une
    /// ligne qui n'est pas du travail (une autre nature que `salaire`) ne porte le detail d'aucun jour.
    fn jours_tenus(self, donnee: Option<Option<QuantiteDeLigne>>, r: &droit::catalogue::Rubrique) -> R<LignePaie> {
        let unite = r.unite;
        // Une ligne qui dit ce qui s'est fait dans le mois (une mention) n'a pas de planning : un jour d'un mois suivant
        // se dit dans la carte de son mois.
        if !self.fait_des_jours_a_venir() && !self.planning().is_empty() {
            return Err(socle::refus!("la ligne « {} » dit des jours du mois : un jour d'un mois suivant se dit dans la carte de son mois.", r.libelle));
        }
        // Le contrat ne dit jour par jour que le travail (`documents::avenant`) : sur une autre ligne, le detail d'un jour
        // n'a pas de sens et ne s'ecrit pas, comme la quantite d'un jour d'une ligne qui ne se compte pas par jour (on
        // change de rubrique : ce qu'elle ne lit pas tombe, rien ne s'en refuse).
        if r.nature != droit::catalogue::NatureDeRubrique::Salaire && self.dates().iter().chain(self.planning()).any(|d| d.detail().is_some()) {
            return self.sans_le_detail().jours_tenus(donnee, r);
        }
        // Un jour ne coche que les cases que sa rubrique se coche jour par jour (`cases_du_jour`) : une autre (on change
        // de rubrique), elle tombe, comme le detail.
        let garde = cases_du_jour(r);
        if self.dates().iter().chain(self.planning()).any(|d| d.cases().iter().any(|k| !garde.contains(k))) {
            let sans = |x: &[DateDeLigne]| x.iter().map(|d| d.ne_cochant_que(garde)).collect::<Vec<_>>();
            return self.avec_les_jours(sans(self.dates()), sans(self.planning())).jours_tenus(donnee, r);
        }
        // Un jour ne dit sa facture que sur un frais qui la prend (`prend_la_facture`) : une autre rubrique, elle tombe.
        if !prend_la_facture(&r.regle()) && self.dates().iter().chain(self.planning()).any(|d| d.facture().is_some()) {
            let sans = |x: &[DateDeLigne]| x.iter().map(|d| d.avec_la_facture(None)).collect::<Vec<_>>();
            return self.avec_les_jours(sans(self.dates()), sans(self.planning())).jours_tenus(donnee, r);
        }
        let dits: Vec<QuantiteDeLigne> = self.dates().iter().filter_map(DateDeLigne::quantite).collect();
        // Leur somme ; `None` : deux unites, qui ne s'ajoutent pas (aucune quantite ne l'egale).
        let mut somme: Option<Option<QuantiteDeLigne>> = Some(None);
        for q in &dits {
            somme = match somme {
                Some(None) => Some(Some(*q)),
                Some(Some(s)) => s.plus(*q).map(Some),
                None => None,
            };
        }
        let tapee = !dits.is_empty() && donnee.is_some_and(|q| somme != Some(q));
        if !tapee {
            if self.planning().iter().any(|d| d.quantite().is_some()) {
                return Err(socle::refus!("un jour d'un mois suivant ne dit pas sa quantité : elle se dit dans la carte de son mois."));
            }
            if !dits.is_empty() && !QuantiteDeLigne::se_compte_par_jour(unite) {
                return Err(socle::refus!("la ligne « {} » ne se compte pas jour par jour : ses jours ne disent pas de quantité.", r.libelle));
            }
            if dits.iter().any(|q| q.unite() != unite) {
                return Err(socle::refus!("la ligne « {} » : la quantité de chaque jour se dit dans l'unité de sa rubrique ({}).", r.libelle, unite));
            }
        }
        let planning: Vec<DateDeLigne> = self.planning().iter().map(|d| d.portant(None)).collect();
        if !QuantiteDeLigne::se_compte_par_jour(unite) || self.quantite_dite().is_none() {
            let dates: Vec<DateDeLigne> = self.dates().iter().map(|d| d.portant(None)).collect();
            return Ok(self.avec_les_jours(dates, planning));
        }
        let n = socle::compte::Compte::de(self.dates());
        // Une par jour coche, quand l'unite se compte ainsi (`par_dates`) ; `None` : des heures, des repas, un autre forfait.
        let une_par_jour = QuantiteDeLigne::par_dates(r, socle::compte::Compte::UN)?;
        // Un jour coche, un forfait : sa quantite est le nombre de ses jours, et ils ne la disent pas. Celle qu'un appelant
        // donne quand meme, ou qu'une carte ecrite avant porte, reste, et la paie le dit (`crate::forfaits_et_jours`).
        if QuantiteDeLigne::compte_ses_jours(r) && !n.est_nul() {
            let dite = match donnee.flatten() {
                Some(q) => Some(q),
                None => somme_des(self.dates().iter().map(|d| d.quantite().or(une_par_jour))),
            };
            let dates: Vec<DateDeLigne> = self.dates().iter().map(|d| d.portant(None)).collect();
            return Ok(self.avec_les_jours(dates, planning).avec_la_quantite(dite));
        }
        let (quantite, parts): (Option<QuantiteDeLigne>, Vec<Option<QuantiteDeLigne>>) = if tapee || dits.is_empty() {
            let q = match self.quantite_dite().flatten() {
                Some(q) => Some(q),
                // Personne ne l'a dite (une quantite videe a la main, `tapee`, reste vide) : une par jour coche.
                None if !tapee && !n.est_nul() => QuantiteDeLigne::par_dates(r, n)?,
                None => None,
            };
            let parts = match q {
                Some(q) => q.repartie(n).into_iter().map(Some).collect(),
                None => vec![None; n.combien()],
            };
            (q, parts)
        } else {
            let parts: Vec<Option<QuantiteDeLigne>> = self.dates().iter().map(|d| d.quantite().or(une_par_jour)).collect();
            // Leur somme, les jours qui n'en disaient pas compris (ils sont tous de l'unite de la ligne : verifie plus haut).
            (somme_des(parts.iter().copied()), parts)
        };
        let repartie: Option<Vec<Option<QuantiteDeLigne>>> = quantite.map(|q| q.repartie(n)).map(|parts| parts.into_iter().map(Some).collect());
        let parts = if repartie.as_ref() == Some(&parts) { vec![None; n.combien()] } else { parts };
        let dates: Vec<DateDeLigne> = self.dates().iter().zip(parts).map(|(d, q)| d.portant(q)).collect();
        Ok(self.avec_les_jours(dates, planning).avec_la_quantite(quantite))
    }

    /// SES HEURES PAR UNITE ET CELLES DE SES JOURS, TENUES ENSEMBLE (maquette validee par Leandre le 02/12/2026 : les
    /// heures d'un service se disent jour par jour, dans la colonne « Heures » du « Détail », et la route en tire les heures
    /// par unite) : une ligne qui dit ses heures (`UnitesEtHeures`), ses jours ranges a leur mois et tenus avec sa quantite
    /// (`jours_ranges`, `jours_tenus`), les tient a leur place dans l'unite de sa rubrique (`UnitesEtHeures::tenue`, la
    /// seule regle). Une autre ligne ne dit pas d'heures par jour : elles tombent (on change de rubrique), comme le detail
    /// d'un jour. Elle ne se compare a rien d'autre qu'elle-meme. C'est aussi ainsi qu'une ligne ecrite se lit, la ou sa
    /// rubrique se connait (`stock::Objet::vue`) : une ligne ecrite avant que ses jours disent leurs heures les y porte.
    pub(crate) fn heures_tenues(self, r: &droit::catalogue::Rubrique) -> R<LignePaie> {
        let sans = |v: &[DateDeLigne]| v.iter().map(|d| d.aux_heures(None)).collect::<Vec<_>>();
        Ok(match self {
            LignePaie::UnitesEtHeures(x) => LignePaie::UnitesEtHeures(x.tenue(QuantiteDeLigne::se_compte_par_jour(r.unite))?),
            autre if autre.dates().iter().chain(autre.planning()).any(|d| d.heures().is_some()) => {
                let (dates, planning) = (sans(autre.dates()), sans(autre.planning()));
                autre.avec_les_jours(dates, planning)
            }
            autre => autre,
        })
    }

    /// SES HEURES TELLES QU'ON LES SAISIT, ses jours ranges au mois ou sa carte vit, la ou la route les montre
    /// (`heures_au_detail`) : tenues (`heures_tenues`). Une ligne qui les dit jour par jour, dans la colonne « Heures » de
    /// son « Détail », n'en dit pas d'autres sur elle : des heures sur la ligne egales a celles de chacun de ses jours du
    /// mois qui en dit ne changent rien ; autres, elles se refusent, en disant ou les ecrire. Celles d'un jour d'un mois
    /// suivant ne se lisent pas (`UnitesEtHeures::tenue`) : rien ne s'en refuse.
    fn heures_saisies(self, r: &droit::catalogue::Rubrique) -> R<LignePaie> {
        if let LignePaie::UnitesEtHeures(x) = &self {
            if x.heures_jour_par_jour(QuantiteDeLigne::se_compte_par_jour(r.unite)) {
                if let Some((jour, du_jour, de_la_ligne)) = x.jour_qui_dit_d_autres_heures() {
                    let h = |x: HeuresParUnite| socle::texte::virgule(socle::grandeurs::sans_zero(x));
                    return Err(socle::refus!(
                        "les heures de cette ligne se saisissent jour par jour, dans son Détail : le {} en dit {}, la ligne en dit {}.",
                        jour.en_bref(),
                        h(du_jour),
                        h(de_la_ligne)
                    ));
                }
            }
        }
        self.heures_tenues(r)
    }

    /// SES HEURES SE DISENT-ELLES JOUR PAR JOUR, dans l'unite `unite` de sa rubrique, ses jours ranges au mois `vit` ou sa
    /// carte vit, quel que soit celui de l'ecran (`UnitesEtHeures::heures_jour_par_jour`) : `Some(true)`, dans la colonne
    /// « Heures » de son « Détail » ; `Some(false)`, en tête de son « Détail » ; `None` : une ligne qui ne dit pas
    /// d'heures.
    pub fn heures_au_detail(&self, unite: Unite, vit: Mois) -> Option<bool> {
        match self.jours_ranges(vit) {
            LignePaie::UnitesEtHeures(x) => Some(x.heures_jour_par_jour(QuantiteDeLigne::se_compte_par_jour(unite))),
            _ => None,
        }
    }

    /// LA QUANTITE DE CHACUN DE SES JOURS DU MOIS, dans l'ordre de ses dates, d'une ligne d'unite `unite` qui se compte
    /// jour par jour (`jours_tenus`) : quand un de ses jours dit sa quantite, celle que chacun dit (un jour qui n'en dit
    /// pas est vide) ; sinon, chaque jour porte sa part de la quantite de la ligne, le reste sur les premiers
    /// (`QuantiteDeLigne::repartie`) ; aucune sans quantite. `None` : une ligne qui ne se compte pas jour par jour.
    pub fn quantites_des_jours(&self, unite: Unite) -> Option<Vec<Option<QuantiteDeLigne>>> {
        self.quantite_dite().filter(|_| QuantiteDeLigne::se_compte_par_jour(unite)).map(|dite| quantites_de_ses_jours(dite, self.dates()))
    }

    /// SA QUANTITE EST-ELLE LE NOMBRE DE SES JOURS COCHES, sur une ligne qui les compte (`QuantiteDeLigne::compte_ses_jours`) ?
    /// `None` : une autre ligne, ou aucun jour coche ; `Some(false)` : une carte ecrite avant, ou un appelant, en dit une autre.
    pub fn autant_que_de_jours(&self, r: &droit::catalogue::Rubrique) -> R<Option<bool>> {
        if !QuantiteDeLigne::compte_ses_jours(r) || self.dates().is_empty() {
            return Ok(None);
        }
        Ok(Some(self.quantite_dite().flatten() == QuantiteDeLigne::par_dates(r, socle::compte::Compte::de(self.dates()))?))
    }

    /// Le prix d'une unite, tel que sa case le dit ; `None` : vide, ou une ligne qui ne paie pas un nombre d'unites.
    pub(crate) fn prix_dit(&self) -> Option<MontantUnitaire> {
        match self {
            LignePaie::Unites(l) => l.taux,
            LignePaie::UnitesEtHeures(l) => l.taux,
            LignePaie::Frais(l) => l.taux,
            _ => None,
        }
    }

    /// CE QU'ELLE PAIE, quand ce qui le dit est rempli : quantite x taux (ou sa base x son pourcentage), tels que ses
    /// cases les disent, ou le montant qu'une ligne au montant dit ; `None` : une case
    /// vide.
    pub fn montant_dit(&self) -> Option<Montant> {
        match self {
            LignePaie::Montant(AuMontant { montant, .. }) | LignePaie::AvantageEnNature(AvantageEnNature { montant, .. }) => return *montant,
            LignePaie::Rappel(r) => return r.montant_verse(),
            _ => {}
        }
        let sa_case = |quantite: Option<QuantiteDeLigne>, taux: Option<MontantUnitaire>| quantite.zip(taux).map(|(q, t)| PaiementDeLigne::de(q, t));
        match self {
            LignePaie::Montant(_) | LignePaie::AvantageEnNature(_) | LignePaie::Rappel(_) | LignePaie::Mention(_) | LignePaie::MajorationDHeures(_) => None,
            LignePaie::Unites(l) => sa_case(l.quantite, l.taux),
            LignePaie::UnitesEtHeures(l) => sa_case(l.quantite, l.taux),
            LignePaie::Frais(l) => sa_case(l.quantite, l.taux),
            LignePaie::Pourcentage(l) => l.base.zip(l.taux_majoration).map(|(b, t)| PaiementDeLigne::Base(b, t.en_coefficient())),
            LignePaie::Composee(Composee { paiement, .. }) | LignePaie::RetenueArret(RetenueArret { paiement, .. }) | LignePaie::Maintien(Maintien { paiement, .. }) => {
                Some(*paiement).filter(|p| !matches!(p, PaiementDeLigne::HeuresMajorees(..)))
            }
            LignePaie::IndemniteJournaliere(l) => Some(PaiementDeLigne::Jours(l.jours, l.taux)),
        }
        .map(PaiementDeLigne::montant)
    }

    /// La quantite qu'elle dit dans sa case, vide ou dite ; `None` : une ligne dont la quantite n'est pas une case.
    fn quantite_dite(&self) -> Option<Option<QuantiteDeLigne>> {
        match self {
            LignePaie::Mention(x) => Some(x.quantite),
            LignePaie::MajorationDHeures(x) => Some(x.quantite),
            LignePaie::Unites(x) => Some(x.quantite),
            LignePaie::UnitesEtHeures(x) => Some(x.quantite),
            LignePaie::Frais(x) => Some(x.quantite),
            _ => None,
        }
    }

    /// La ligne, la case de sa quantite devenue `quantite` ; une ligne dont la quantite n'est pas une case reste telle.
    fn avec_la_quantite(self, quantite: Option<QuantiteDeLigne>) -> LignePaie {
        let mut l = self;
        match &mut l {
            LignePaie::Mention(x) => x.quantite = quantite,
            LignePaie::MajorationDHeures(x) => x.quantite = quantite,
            LignePaie::Unites(x) => x.quantite = quantite,
            LignePaie::UnitesEtHeures(x) => x.quantite = quantite,
            LignePaie::Frais(x) => x.quantite = quantite,
            _ => {}
        }
        l
    }

    /// La ligne sans sa quantite (celle d'une ligne coupee a la fin d'un contrat, `crate::lignes_coupees_a_la_fin`) ; une
    /// ligne dont la quantite n'est pas une case telle quelle.
    pub fn sans_quantite(&self) -> LignePaie {
        let mut l = self.clone();
        match &mut l {
            LignePaie::Mention(x) => x.quantite = None,
            LignePaie::MajorationDHeures(x) => x.quantite = None,
            LignePaie::Unites(x) => x.quantite = None,
            LignePaie::UnitesEtHeures(x) => x.quantite = None,
            LignePaie::Frais(x) => x.quantite = None,
            _ => {}
        }
        l
    }

    /// LA LIGNE SANS LE DETAIL DE SES JOURS (`JourDeLigne::detail`), ce que la paie en voit : seul le contrat ecrit le lit,
    /// et le changer demande un avenant, jamais un bulletin rectificatif ni une DSN (`etats::egales_sans_avis`).
    pub fn sans_le_detail(&self) -> LignePaie {
        let sans = |x: &[DateDeLigne]| x.iter().map(DateDeLigne::sans_le_detail).collect::<Vec<_>>();
        self.avec_les_jours(sans(self.dates()), sans(self.planning()))
    }

    /// CE QUE LA LIGNE CONVIENT, JOUR PAR JOUR : une ligne par jour du mois, qui dit elle-meme sa quantite, ses heures
    /// et son lieu, ou qu'ils soient ecrits (sur le jour ou sur la ligne) ; le lieu du contrat (`lieu`) redit n'ajoute
    /// rien, et ne s'y dit pas. Rien de ce que le contrat ne dit pas : une case cochee, une facture, le palier d'une
    /// affectation. Une ligne qui ne se compte pas jour par jour (`unite`, celle de sa rubrique : une semaine, un
    /// montant) reste une, ses jours dans l'ordre.
    fn jour_par_jour(&self, unite: Unite, lieu: Option<&str>) -> R<Vec<LignePaie>> {
        let mut nue = self.clone();
        let par_jour = !self.dates().is_empty() && QuantiteDeLigne::se_compte_par_jour(unite);
        let mut heures = None;
        let ici = match &mut nue {
            LignePaie::Unites(l) => l.lieu.take(),
            LignePaie::UnitesEtHeures(l) => {
                if par_jour {
                    heures = l.heures_ecrites();
                    l.heures = None;
                }
                l.lieu.take()
            }
            LignePaie::Frais(l) => {
                (l.cases, l.affectation, l.marques) = (Vec::new(), None, Marques::default());
                l.lieu.take()
            }
            _ => None,
        };
        let ailleurs = |x: &String| !x.is_empty() && Some(x.as_str()) != lieu;
        let dit = |d: &DateDeLigne, quantite: Option<QuantiteDeLigne>| {
            let j = d.ce_qu_il_dit();
            let lieu = d.lieu().or_else(|| ici.clone()).filter(ailleurs);
            DateDeLigne::rangee(JourDeLigne { quantite, heures: j.heures.or(heures), lieu, cases: Vec::new(), facture: None, affectation: None, ..j })
        };
        if par_jour {
            let quantites = quantites_de_ses_jours(self.quantite_dite().flatten(), self.dates());
            return Ok(self.dates().iter().zip(quantites).map(|(d, q)| nue.avec_les_jours(vec![dit(d, None)], Vec::new()).avec_la_quantite(q)).collect());
        }
        let mut jours: Vec<DateDeLigne> = self.dates().iter().map(|d| dit(d, d.quantite())).collect();
        jours.sort_by_key(DateDeLigne::jour);
        if jours.is_empty() {
            match &mut nue {
                LignePaie::Unites(l) => l.lieu = ici.filter(ailleurs),
                LignePaie::UnitesEtHeures(l) => l.lieu = ici.filter(ailleurs),
                LignePaie::Frais(l) => l.lieu = ici.filter(ailleurs),
                _ => {}
            }
        }
        Ok(vec![nue.avec_les_jours(jours, Vec::new())])
    }

    /// CE QUE LES LIGNES D'UN MOIS CONVIENNENT, tel que deux versions d'un contrat se comparent (`convenu`) : chaque jour
    /// (`jour_par_jour`), et une seule fois ce que deux lignes disent d'un meme jour au meme taux (un cachet et un cachet :
    /// deux cachets). Ni le nombre des lignes, ni leur ordre n'y comptent. Le planning est a ses mois. Chaque ligne vient
    /// avec l'unite de sa rubrique ; `lieu` : celui du contrat. Le taux vient en dernier dans l'ordre rendu : une ligne
    /// dont lui seul change garde sa place.
    pub(crate) fn convenues<'a>(lignes: impl IntoIterator<Item = (&'a LignePaie, Unite)>, lieu: Option<&str>) -> R<Vec<LignePaie>> {
        let mut out: Vec<LignePaie> = Vec::new();
        let du_mois = lignes.into_iter().filter(|(l, _)| l.planning().is_empty() || !l.dates().is_empty());
        let mut jours = Vec::new();
        for (l, unite) in du_mois {
            jours.extend(l.jour_par_jour(unite, lieu)?);
        }
        for l in jours {
            let ensemble = out.iter_mut().find(|x| x.premier_jour().is_some() && x.sans_quantite() == l.sans_quantite()).and_then(|x| {
                let total = x.quantite_dite().flatten()?.plus(l.quantite_dite().flatten()?)?;
                Some((x, total))
            });
            match ensemble {
                Some((x, total)) => *x = x.clone().avec_la_quantite(Some(total)),
                None => out.push(l),
            }
        }
        out.sort_by_cached_key(|l| {
            let mut sans_taux = l.clone();
            if let Some(taux) = sans_taux.taux_saisi_mut() {
                *taux = None;
            }
            (l.premier_jour(), l.rubrique().to_string(), socle::ecriture::comparable(&sans_taux), socle::ecriture::comparable(l))
        });
        Ok(out)
    }

    /// Ou une ligne de frais se passe hors de la metropole : le lieu de sa mission (`Frais::pays`), ou son territoire.
    pub fn hors_de_la_metropole(&self) -> Option<&str> {
        match self {
            LignePaie::Frais(f) => f.pays.as_ref().map(|p| p.texte()).or(f.territoire.map(TerritoireHorsMetropole::dit)),
            _ => None,
        }
    }

    /// Tient-elle ce que `promis` disait : la meme rubrique, un taux et une quantite au moins egaux ? Une ligne qui n'a pas
    /// de case du taux, ou l'a vide, ne tient que ce qu'elle redit.
    pub(crate) fn tient(&self, promis: &LignePaie) -> bool {
        match (self.taux_saisi().flatten(), promis.taux_saisi().flatten()) {
            (Some(taux), Some(ancien)) => {
                let quantite = match (self.quantite_dite().flatten(), promis.quantite_dite().flatten()) {
                    (_, None) => true,
                    (None, Some(_)) => false,
                    (Some(a), Some(b)) => a.au_moins(b),
                };
                self.rubrique() == promis.rubrique() && taux >= ancien && quantite
            }
            _ => self == promis,
        }
    }

    /// La ligne, la case de son taux a `taux` ; une ligne qui n'a pas cette case reste telle.
    pub(crate) fn au_taux(mut self, taux: MontantUnitaire) -> LignePaie {
        if let Some(case) = self.taux_saisi_mut() {
            *case = Some(taux);
        }
        self
    }

    /// LA LIGNE D'UN JOUR CONVENU (`convenues`) RAMENEE A CE QUE LE PAPIER DISAIT DE CE JOUR (`signee`), quand elle ne fait
    /// que le remplir : ce qu'il laissait a dire (la quantite, les heures par unite d'un jour du planning), et des
    /// heures en plus. Le reste demeure, et se compare : moins d'heures, un taux, un lieu.
    pub(crate) fn ramenee_au_jour(&self, signee: &LignePaie) -> LignePaie {
        let quantite = match (self.quantite_dite().flatten(), signee.quantite_dite().flatten()) {
            (_, None) => None,
            (Some(QuantiteDeLigne::Heures(a)), Some(QuantiteDeLigne::Heures(b))) if a > b && !self.dates().is_empty() => Some(QuantiteDeLigne::Heures(b)),
            (q, _) => q,
        };
        let laisse = |d: &DateDeLigne| signee.dates().iter().any(|s| s.jour() == d.jour() && s.heures().is_none());
        let jours = self.dates().iter().map(|d| if laisse(d) { DateDeLigne::rangee(JourDeLigne { heures: None, ..d.ce_qu_il_dit() }) } else { d.clone() }).collect();
        self.avec_les_jours(jours, self.planning().to_vec()).avec_la_quantite(quantite)
    }

    /// CHANGE-T-ELLE LE CONTRAT ? Non pour une ligne d'une rubrique que la livraison range hors du contrat
    /// (`droit::catalogue::ne_change_pas_le_contrat`) : l'ajouter, la changer ou la retirer ne demande pas d'avenant
    /// (`etats::a_refaire`), et le contrat ecrit ne l'imprime pas (`documents::avenant`) ; la paie et les declarations la
    /// lisent comme les autres.
    /// `regles` : celles de la compagnie (`LuDeLaCompagnie::regles`).
    pub fn change_le_contrat(&self, regles: &droit::catalogue::Regles) -> R<bool> {
        Ok(!droit::catalogue::ne_change_pas_le_contrat(&regles.de(self.rubrique()))?)
    }

    /// FAIT-ELLE DES JOURS DE TRAVAIL de l'engagement (`crate::jours_des_lignes`) ? Non pour une ligne de frais (`frais`)
    /// une mention et une majoration d'heures, qui disent ce qui s'est passe des jours que le travail fait deja.
    pub fn fait_des_jours(&self) -> bool {
        !matches!(self, LignePaie::Frais(_) | LignePaie::Mention(_) | LignePaie::MajorationDHeures(_))
    }

    /// PAIE-T-ELLE QUELQUE CHOSE ? Non pour une mention, qui dit une quantite et ne paie rien (`Mention`) : un lecteur des
    /// lignes d'une carte qui compte ce qui se paie (un jour paye pendant un imprevu, `imprevus`) ne la voit pas.
    pub fn paie(&self) -> bool {
        !matches!(self, LignePaie::Mention(_))
    }

    /// PEUT-ELLE DIRE DES JOURS A VENIR (`planning`) ? Non pour une mention ni une majoration d'heures, qui disent ce qui
    /// s'est fait dans le mois.
    fn fait_des_jours_a_venir(&self) -> bool {
        !matches!(self, LignePaie::Mention(_) | LignePaie::MajorationDHeures(_))
    }

    /// La ligne sans ce que le moteur pose pour l'ecran (`Marques`), telle qu'elle s'ecrit.
    pub fn sans_marques(&self) -> LignePaie {
        let mut l = self.clone();
        if let LignePaie::Frais(f) = &mut l {
            f.marques = Marques::default();
        }
        l
    }

    /// Ou se joue la ligne, quand elle le dit.
    pub fn lieu(&self) -> Option<&str> {
        match self {
            LignePaie::Unites(l) => l.lieu.as_deref(),
            LignePaie::UnitesEtHeures(l) => l.lieu.as_deref(),
            _ => None,
        }
    }

    /// Ce que la ligne dit d'elle-meme sur le bulletin (`calcul::LigneBrut::precision`).
    pub fn precision(&self) -> Option<&str> {
        match self {
            LignePaie::Composee(l) => l.precision.as_deref(),
            _ => None,
        }
    }

    /// Le libelle que la compagnie a saisi pour la ligne (`Composee::libelle`), quand il est dit.
    pub fn libelle_saisi(&self) -> Option<&str> {
        match self {
            LignePaie::Composee(l) => l.libelle.as_deref(),
            _ => None,
        }
    }

    /// Le genre d'un avantage en nature, s'il est dit (`droit::catalogue::code_54`).
    pub fn genre(&self) -> Option<AutreElementDeRevenuBrut> {
        match self {
            LignePaie::AvantageEnNature(l) => l.genre,
            _ => None,
        }
    }

    /// Le rappel de salaire, si c'en est un (`RappelDeSalaire`).
    pub fn rappel(&self) -> Option<&RappelDeSalaire> {
        match self {
            LignePaie::Rappel(l) => Some(l),
            _ => None,
        }
    }

    /// La ligne de frais, si c'en est une.
    pub fn frais(&self) -> Option<&Frais> {
        match self {
            LignePaie::Frais(l) => Some(l),
            _ => None,
        }
    }

    /// La ligne de frais, a changer.
    pub fn frais_mut(&mut self) -> Option<&mut Frais> {
        match self {
            LignePaie::Frais(l) => Some(l),
            _ => None,
        }
    }

    /// Ce que le moteur a pose sur elle pour l'ecran (une ligne de frais).
    pub fn marques(&self) -> Option<&Marques> {
        self.frais().map(|f| &f.marques)
    }

    /// Une indemnite journaliere subrogee ?
    pub fn est_indemnite_journaliere(&self) -> bool {
        matches!(self, LignePaie::IndemniteJournaliere(_))
    }

    /// La retenue d'un arret de travail ?
    pub fn est_retenue_arret(&self) -> bool {
        matches!(self, LignePaie::RetenueArret(_))
    }

    /// L'assiette du prelevement a la source d'une indemnite journaliere nette reversee.
    pub fn assiette_pas(&self) -> Option<Montant> {
        match self {
            LignePaie::IndemniteJournaliere(l) => l.assiette_pas,
            _ => None,
        }
    }

    /// Ce qu'il faut pour reconstituer un maintien garanti en net.
    pub fn reconstitution(&self) -> Option<&crate::maintien::Reconstitution> {
        match self {
            LignePaie::Maintien(l) => l.reconstitution.as_deref(),
            _ => None,
        }
    }

    /// Ses jours du mois.
    pub fn jours(&self) -> Vec<Jour> {
        self.dates().iter().map(DateDeLigne::jour).collect()
    }

    /// Le premier jour de la ligne (ses dates, puis son planning) ; `None` : elle n'en a pas.
    pub fn premier_jour(&self) -> Option<Jour> {
        self.dates().first().or(self.planning().first()).map(DateDeLigne::jour)
    }

    /// LE JOUR OU SA RUBRIQUE SE LIT, sur la carte du mois `mois` : son premier jour, sinon le dernier jour du mois.
    pub fn jour_de_sa_rubrique(&self, mois: Mois) -> Jour {
        match self.premier_jour() {
            Some(j) => j,
            None => mois.dernier_jour(),
        }
    }

    /// Une ligne en pourcentage, sa base et son pourcentage positifs ; une autre passe.
    pub fn verifier_pourcentage(&self) -> R<()> {
        let LignePaie::Pourcentage(l) = self else { return Ok(()) };
        if l.base.is_some_and(|b| b < Montant::ZERO) || l.taux_majoration.is_some_and(|p| p < Taux::ZERO) {
            return Err(socle::refus!("Ligne << {} >> : base et pourcentage sont positifs.", l.rubrique));
        }
        Ok(())
    }

    /// SA FORME CANONIQUE, pour les empreintes : ses nombres en texte normalise, sans ce que le moteur pose
    /// pour l'ecran (`Marques`).
    pub fn canon(&self) -> LignePaie {
        fn o<G: socle::grandeurs::Grandeur>(x: Option<G>) -> Option<G> {
            x.map(sans_zero)
        }
        fn qo(x: Option<QuantiteDeLigne>) -> Option<QuantiteDeLigne> {
            x.map(QuantiteDeLigne::sans_zero)
        }
        fn jo(x: Vec<DateDeLigne>) -> Vec<DateDeLigne> {
            x.iter().map(|d| d.portant(qo(d.quantite()))).collect()
        }
        match self.clone() {
            LignePaie::Mention(l) => LignePaie::Mention(l.canon()),
            LignePaie::MajorationDHeures(l) => {
                LignePaie::MajorationDHeures(MajorationDHeures { quantite: qo(l.quantite), taux_majoration: o(l.taux_majoration), dates: jo(l.dates), ..l })
            }
            LignePaie::Unites(l) => LignePaie::Unites(Unites { quantite: qo(l.quantite), taux: o(l.taux), dates: jo(l.dates), ..l }),
            LignePaie::UnitesEtHeures(l) => {
                LignePaie::UnitesEtHeures(UnitesEtHeures { quantite: qo(l.quantite), taux: o(l.taux), heures: o(l.heures), dates: jo(l.dates), ..l })
            }
            LignePaie::Frais(l) => LignePaie::Frais(Frais { quantite: qo(l.quantite), taux: o(l.taux), marques: Marques::default(), dates: jo(l.dates), ..l }),
            LignePaie::Pourcentage(l) => LignePaie::Pourcentage(EnPourcentage { base: o(l.base), taux_majoration: o(l.taux_majoration), ..l }),
            LignePaie::Montant(l) => LignePaie::Montant(AuMontant { montant: o(l.montant), ..l }),
            LignePaie::AvantageEnNature(l) => LignePaie::AvantageEnNature(AvantageEnNature { montant: o(l.montant), ..l }),
            LignePaie::Rappel(l) => LignePaie::Rappel(RappelDeSalaire { montant: l.montant.map(StrictementPositif::sans_zero), ..l }),
            LignePaie::Composee(l) => LignePaie::Composee(Composee { paiement: l.paiement.sans_zero(), heures: o(l.heures), ..l }),
            LignePaie::RetenueArret(l) => LignePaie::RetenueArret(RetenueArret { paiement: l.paiement.sans_zero(), ..l }),
            LignePaie::IndemniteJournaliere(l) => {
                LignePaie::IndemniteJournaliere(IndemniteJournaliere { jours: sans_zero(l.jours), taux: sans_zero(l.taux), assiette_pas: o(l.assiette_pas), ..l })
            }
            LignePaie::Maintien(l) => LignePaie::Maintien(Maintien { paiement: l.paiement.sans_zero(), ..l }),
        }
    }
}

// ------------------------------------------------------------------ la porte

/// LES VALEURS QU'UNE LIGNE SAISIE PEUT DIRE, chacune une cle de sa forme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cle {
    Rubrique,
    Quantite,
    Taux,
    Heures,
    Base,
    TauxMajoration,
    Montant,
    Genre,
    Territoire,
    /// Le pays d'une journee a l'etranger (`Frais::pays`).
    Pays,
    /// Le palier de l'affectation sur un meme lieu qu'une ligne de frais choisit (`Frais::affectation`).
    Affectation,
    Cases,
    Lieu,
    Dates,
    Planning,
    /// Le taux horaire qu'une majoration d'heures majore (`MajorationDHeures::majore`).
    Majore,
    /// Le mois qu'un rappel de salaire corrige (`RappelDeSalaire::mois_rappele`).
    MoisRappele,
}

impl Cle {
    /// Une cle que la ligne peut omettre : absente, elle est vide (le lieu, les jours, le planning, et pour un repas ou
    /// une nuitee le territoire, le palier de l'affectation et les cases, pour une restauration les cases ; le taux
    /// majore, qui ne se dit que quand les lignes d'heures de la carte ont plusieurs taux).
    pub fn facultative(self) -> bool {
        matches!(self, Cle::Territoire | Cle::Affectation | Cle::Cases | Cle::Lieu | Cle::Dates | Cle::Planning | Cle::Majore)
    }

    /// Sa cle, telle que la ligne l'ecrit.
    pub fn nom(self) -> &'static str {
        match self {
            Cle::Rubrique => "rubrique",
            Cle::Quantite => "quantite",
            Cle::Taux => "taux",
            Cle::Heures => "heures",
            Cle::Base => "base",
            Cle::TauxMajoration => "taux_majoration",
            Cle::Montant => "montant",
            Cle::Genre => "genre",
            Cle::Territoire => "territoire",
            Cle::Pays => "pays",
            Cle::Affectation => "affectation",
            Cle::Cases => "cases",
            Cle::Lieu => "lieu",
            Cle::Dates => "dates",
            Cle::Planning => "planning",
            Cle::Majore => "majore",
            Cle::MoisRappele => "mois_rappele",
        }
    }

    /// LE RANG DE SA COLONNE parmi les colonnes fixes de toutes les lignes d'une carte (`COLONNES` ; la mise en page
    /// generale d'une ligne, maquette validee par Leandre le 02/12/2026 : « Rubrique, Jours, Quantité, Taux, Montant » ;
    /// « la ligne du haut est fixe », « une place que la rubrique ne prend pas reste là, vide », « on n'ajoute pas de
    /// place à la ligne du haut ») : la rubrique, les jours (ceux du mois et des mois suivants, un seul calendrier), la
    /// quantite (ou la base d'un pourcentage), le taux (ou le pourcentage, apres le taux majore d'une majoration d'heures ;
    /// Leandre, 29/11/2026 : « × [15] % » se lit seul), le montant. `None` : une cle qui n'a pas de colonne, qui se dit
    /// sous la ligne, sous « Avancé » ou dans son detail (`place`), ou une liste a cocher.
    pub fn colonne(self) -> Option<usize> {
        match self {
            Cle::Rubrique => Some(0),
            // Le mois qu'un rappel de salaire corrige se choisit a la place de ses jours (maquette validee par Leandre le
            // 03/12/2026).
            Cle::Dates | Cle::Planning | Cle::MoisRappele => Some(1),
            Cle::Quantite | Cle::Base => Some(2),
            // Le taux majore se choisit la ou les autres lignes disent leur taux.
            Cle::Taux | Cle::Majore | Cle::TauxMajoration => Some(3),
            // Le montant d'une ligne au montant (un defraiement au reel, une prime) se tape la ou il se lit, sous
            // « Montant » (Leandre, 19/12/2026 : « c'est mieux une case montant ») ; une autre ligne y montre ce qu'elle
            // paie, calcule.
            Cle::Montant => Some(4),
            Cle::Heures | Cle::Lieu | Cle::Territoire | Cle::Pays | Cle::Affectation | Cle::Cases | Cle::Genre => None,
        }
    }

    /// SA PLACE SUR LA LIGNE (maquettes validees par Leandre le 02/12/2026 : « tout ce qui n'est pas la ligne du haut va
    /// dans le Détail », « sous la ligne, il ne reste rien ») : le territoire d'un frais de deplacement (hors de la
    /// metropole) et le palier de son affectation sur un meme lieu, rarement changes, valent pour toute la ligne : au pied
    /// de son « Détail », replies ; le pays d'une journee a l'etranger, au pied de son « Détail », visible ; le lieu et les
    /// heures par unite n'ont pas de colonne : la route les rend ligne par ligne, dans le « Détail » sous la ligne
    /// (`routes::mois::JourRendu`), jour par jour, ou en tête de ce « Détail » pour les heures d'une semaine, d'un mois ou
    /// d'une ligne sans jour du mois (`UnitesEtHeures::heures_jour_par_jour`) ; le
    /// genre d'un avantage en nature, seule case de plus d'une ligne sans jours, sans quantite et sans taux, sur la ligne,
    /// son nom devant ; les autres cles de sa forme sont de base.
    pub fn place(self) -> crate::carte::PlaceDeLaCase {
        use crate::carte::PlaceDeLaCase as P;
        match self {
            Cle::Territoire | Cle::Affectation => P::PiedDuDetail,
            Cle::Pays => P::PiedDuDetailVisible,
            Cle::Genre => P::SurLaLigne,
            Cle::Lieu | Cle::Heures => P::Rendue,
            // Le taux majore n'est une case que quand il se choisit (`taux_a_choisir`) : la route la rend sur la ligne, avec
            // ses choix (`routes::mois::LigneRendue`).
            Cle::Majore => P::Rendue,
            Cle::Rubrique | Cle::Quantite | Cle::Taux | Cle::Base | Cle::TauxMajoration | Cle::Montant | Cle::Cases | Cle::Dates | Cle::Planning | Cle::MoisRappele => P::Base,
        }
    }
}

/// LES COLONNES FIXES DES LIGNES D'UNE CARTE, dans leur ordre (`Cle::colonne` donne leur rang) : chacune la cle qui lui
/// donne son titre. Toutes sont la sur chaque carte, meme vides.
pub const COLONNES: [Cle; 5] = [Cle::Rubrique, Cle::Dates, Cle::Quantite, Cle::Taux, Cle::Montant];

/// LA FORME QUE LE CATALOGUE DEMANDE D'UNE LIGNE DE SA RUBRIQUE : ce que dit sa `saisie`, et sa nature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormeSaisie {
    Unites,
    /// Une ligne en unites qui dit ses heures par unite : une journee, un service, une activite connexe, jour par jour,
    /// dans son « Détail » (`JourDeLigne::heures` ; maquette validee par Leandre le 02/12/2026 : la colonne « Heures »
    /// apres la quantite) ; une semaine, un salaire au mois, ou une ligne qui n'a pas encore de jour du mois, au pied de
    /// son « Détail », visibles (`UnitesEtHeures::heures_jour_par_jour`, la seule regle de leur place).
    UnitesEtHeures,
    /// Un frais de deplacement (repas, nuitee, double residence) : sa limite d'exoneration se choisit par son territoire
    /// et les cases de chacun de ses jours, qui se cochent dans son « Détail » (`frais_coches_par_jour`, `frais_au_dela`,
    /// `crate::a_un_lieu`) ; son territoire et son palier se choisissent au pied de ce detail (`Cle::place`).
    Frais,
    /// Une journee a l'etranger (`crate::JOURNEE_A_L_ETRANGER`) : son pays, et ce que la compagnie a paye elle-meme, qui
    /// reduisent sa limite, le palier de son affectation sur un meme lieu, et la facture de chaque jour qui exonere ce qui
    /// la depasse (`crate::journees_a_l_etranger`).
    JourneeALEtranger,
    /// Un frais au forfait a une limite seule (la restauration sur le lieu de travail, l'installation, `frais_au_dela`) : ni lieu ni case
    /// qui choisisse sa limite ; la facture de chaque jour se tape dans son « Détail » (`prend_la_facture`).
    FraisALimiteSeule,
    /// Les autres frais au forfait : ni lieu, ni limite, ni case.
    FraisSansLieu,
    /// L'indemnite kilometrique (`crate::INDEMNITE_KILOMETRIQUE`) : ses kilometres seuls ; le moteur en paie le bareme
    /// (`crate::kilometres_au_bareme`), sa ligne n'a pas de taux.
    FraisAuBareme,
    Pourcentage,
    /// LA PRISE EN CHARGE DE L'ABONNEMENT DE TRANSPORT (`crate::ABONNEMENT_TRANSPORT`) : une ligne en pourcentage qui se
    /// lit comme une ligne de cachet (Leandre, 02/12/2026 : « 100 % Abonnement de transport à 86,00 € = 86,00 € ») : la part
    /// que la compagnie rembourse, en quantite, et le prix de l'abonnement du mois, en taux ; le montant se calcule. Pas de
    /// jour : elle vaut pour le mois, et revient chaque mois d'un contrat paye au mois jusqu'a ce qu'on la change
    /// (`stock::Objet::lignes_qui_reviennent`).
    Abonnement,
    Montant,
    /// Un avantage en nature (`AvantageEnNature`) : son montant et son genre. Pas de jour : sur la carte d'un contrat paye
    /// au mois, il vaut pour le mois et revient chaque mois jusqu'a ce qu'on le change
    /// (`stock::Objet::lignes_qui_reviennent`).
    AvantageEnNature,
    /// Un rappel de salaire (`RappelDeSalaire`) : le mois qu'il corrige et son montant.
    Rappel,
    /// Une mention (`Mention`) : sa quantite et ses jours du mois, rien qui paie.
    Mention,
    /// Une majoration d'heures (`MajorationDHeures`) : ses heures, son pourcentage, ses jours du mois, et le taux horaire
    /// qu'elle majore quand il faut le dire.
    MajorationDHeures,
}

impl FormeSaisie {
    /// LA FORME D'UNE LIGNE DE LA RUBRIQUE `r`, telle que son catalogue la declare (`saisie` ; `jours`, celle de la
    /// semaine, ce sont les dates de la ligne) ; `None` : une rubrique que le moteur pose (`saisie` vide), qui ne se saisit
    /// pas. Une `saisie` que le moteur ne sait pas ranger, ou qui ne va pas avec son unite (une base et un pourcentage
    /// pour une rubrique en pourcentage, une quantite et un taux pour les autres), est une rubrique mal decrite : refus.
    pub fn de(r: &droit::catalogue::Rubrique) -> R<Option<FormeSaisie>> {
        use droit::catalogue::CaseSaisie as C;
        let mut dit: Vec<C> = r.saisie.iter().copied().filter(|s| *s != C::Jours).collect();
        dit.sort_unstable();
        let frais = r.nature == droit::catalogue::NatureDeRubrique::Frais;
        let pourcentage = r.unite == Unite::Pourcentage;
        let mention = r.nature == droit::catalogue::NatureDeRubrique::Mention;
        Ok(Some(match (dit.as_slice(), frais) {
            ([C::Quantite], false) if mention && !pourcentage => FormeSaisie::Mention,
            _ if mention => {
                return Err(socle::refus!(
                    socle::du_logiciel!("La rubrique « {} » est mal décrite : une mention se saisit par sa seule quantité (saisie : quantite, jours)."),
                    r.libelle
                ))
            }
            ([C::Quantite, C::Taux], false) if !pourcentage => FormeSaisie::Unites,
            ([C::Quantite, C::Taux], true) if !pourcentage && r.regle() == crate::JOURNEE_A_L_ETRANGER => FormeSaisie::JourneeALEtranger,
            ([C::Quantite, C::Taux], true) if !pourcentage && crate::a_un_lieu(&r.regle()) => FormeSaisie::Frais,
            ([C::Quantite, C::Taux], true) if !pourcentage && crate::a_une_limite(&r.regle()) => FormeSaisie::FraisALimiteSeule,
            ([C::Quantite, C::Taux], true) if !pourcentage => FormeSaisie::FraisSansLieu,
            ([C::Quantite], true) if !pourcentage && r.regle() == crate::INDEMNITE_KILOMETRIQUE => FormeSaisie::FraisAuBareme,
            ([C::Quantite, C::Taux, C::Heures], false) if !pourcentage => FormeSaisie::UnitesEtHeures,
            ([C::Quantite, C::TauxMajoration], false) if r.unite == Unite::Heure => FormeSaisie::MajorationDHeures,
            ([C::Base, C::TauxMajoration], true) if pourcentage && r.regle() == crate::ABONNEMENT_TRANSPORT => FormeSaisie::Abonnement,
            ([C::Base, C::TauxMajoration], _) if pourcentage => FormeSaisie::Pourcentage,
            ([C::Montant], _) => FormeSaisie::Montant,
            ([C::Montant, C::Genre], _) => FormeSaisie::AvantageEnNature,
            ([C::MoisRappele, C::Montant], false) if !pourcentage => FormeSaisie::Rappel,
            ([], _) => return Ok(None),
            _ => {
                return Err(socle::refus!(
                    socle::du_logiciel!("La rubrique « {} » est mal décrite : sa saisie ({}) ne dit pas une forme de ligne."),
                    r.libelle,
                    r.saisie.iter().map(|s| s.cle()).collect::<Vec<_>>().join(", ")
                ))
            }
        }))
    }

    /// Les cles qu'une ligne de cette forme peut dire (la route etat les donne a la page, `rubriques[].cles`), dans l'ordre de la ligne : celles de `Cle::facultative` peuvent
    /// s'omettre, les autres se donnent (`null` tant que la case est vide). Une autre cle n'existe pas pour cette forme.
    pub fn cles(self) -> &'static [Cle] {
        use Cle::*;
        match self {
            FormeSaisie::Unites => &[Dates, Planning, Quantite, Rubrique, Taux, Lieu],
            // Ses heures par unite se disent a la place que leur donne `UnitesEtHeures::tenue`.
            FormeSaisie::UnitesEtHeures => &[Dates, Planning, Quantite, Rubrique, Taux, Heures, Lieu],
            // Une ligne de frais n'a pas de case de lieu (`gardees`) : le lieu d'un frais hors de la metropole, qui change
            // sa limite, est son territoire ; sa limite de grand deplacement suit le palier de l'affectation sur un meme
            // lieu (`Frais::affectation`). Ses cases se cochent jour par jour (`JourDeLigne::cases`), dans ses dates ; une
            // ligne sans jour les porte sur elle (`Cases`), sous la ligne, et `LigneDonnee::ranger` les porte sur chacun
            // des jours qu'elle prend.
            FormeSaisie::Frais => &[Dates, Planning, Quantite, Rubrique, Taux, Territoire, Affectation, Cases],
            // Une journee a l'etranger : son pays, le palier de son affectation sur un meme lieu, et ses cases, jour par
            // jour (ce que la compagnie a paye) et sa facture, comme un frais de deplacement.
            FormeSaisie::JourneeALEtranger => &[Dates, Planning, Quantite, Rubrique, Taux, Pays, Affectation, Cases],
            FormeSaisie::FraisALimiteSeule => &[Dates, Planning, Quantite, Rubrique, Taux, Cases],
            FormeSaisie::FraisSansLieu => &[Dates, Planning, Quantite, Rubrique, Taux],
            // Sans jours : le BOSS (frais professionnels, § 390) demande le justificatif des deplacements et des kilometres,
            // que la compagnie garde ; le moteur ne lisait les jours que pour dater le bareme et le vehicule, qu'il date au
            // dernier jour du mois (`crate::kilometres_au_bareme`).
            FormeSaisie::FraisAuBareme => &[Quantite, Rubrique],
            FormeSaisie::Pourcentage => &[Base, Rubrique, TauxMajoration],
            // La part remboursee d'abord, puis la rubrique, puis le prix : « 100 % Abonnement de transport à 86,00 € ».
            FormeSaisie::Abonnement => &[TauxMajoration, Rubrique, Base],
            FormeSaisie::Montant => &[Rubrique, Montant],
            FormeSaisie::AvantageEnNature => &[Rubrique, Montant, Genre],
            FormeSaisie::Rappel => &[Rubrique, MoisRappele, Montant],
            // Ce qu'elle dit s'est fait dans le mois et se sait apres coup, au moment de la paie (Leandre, 29/11/2026) :
            // ses jours du mois, pas de planning.
            FormeSaisie::Mention => &[Dates, Quantite, Rubrique],
            FormeSaisie::MajorationDHeures => &[Dates, Quantite, Rubrique, Majore, TauxMajoration],
        }
    }

    /// LES CLES QUE LE MOTEUR CALCULE pour cette forme : une ligne lue (`saisie`) les porte, aucune case ne les saisit, et
    /// la porte ne les lit pas, pour qu'une ligne lue et renvoyee telle quelle passe (la fiche d'`enregistrer-saisie` le
    /// promet). Le taux d'une indemnite kilometrique : celui du bareme (`crate::kilometres_au_bareme`).
    pub fn calculees(self) -> &'static [Cle] {
        match self {
            FormeSaisie::FraisAuBareme => &[Cle::Taux],
            FormeSaisie::Frais
            | FormeSaisie::FraisALimiteSeule
            | FormeSaisie::FraisSansLieu
            | FormeSaisie::JourneeALEtranger
            | FormeSaisie::Unites
            | FormeSaisie::UnitesEtHeures
            | FormeSaisie::Pourcentage
            | FormeSaisie::Abonnement
            | FormeSaisie::Montant
            | FormeSaisie::AvantageEnNature
            | FormeSaisie::Rappel
            | FormeSaisie::Mention
            | FormeSaisie::MajorationDHeures => &[],
        }
    }

    /// LES CLES GARDEES de cette forme : une ligne peut les dire (facultatives) et les garde telles qu'elles sont
    /// ecrites, mais aucune case ne les montre ni ne les saisit (elles ne sont pas dans `cles`). Le lieu d'une ligne de
    /// frais : rien ne le lit, et une ligne ecrite le porte. Les jours d'une indemnite kilometrique ne se saisissent
    /// pas (le moteur paie le bareme, au dernier jour du mois, `FormeSaisie::cles`) : un appelant qui les donne se voit
    /// dire de les retirer (son taux, que le moteur calcule, ne se lit pas : `calculees`) ; une ligne ecrite avant se lit
    /// sans ses jours (`FraisEcrit`), et le taux qu'une paie ecrite porte est celui qu'elle a paye
    /// (`crate::Engagement::kilometres_ecrits`).
    pub fn gardees(self) -> &'static [Cle] {
        match self {
            FormeSaisie::Frais | FormeSaisie::FraisALimiteSeule | FormeSaisie::FraisSansLieu | FormeSaisie::FraisAuBareme => &[Cle::Lieu],
            FormeSaisie::JourneeALEtranger
            | FormeSaisie::Unites
            | FormeSaisie::UnitesEtHeures
            | FormeSaisie::Pourcentage
            | FormeSaisie::Abonnement
            | FormeSaisie::Montant
            | FormeSaisie::AvantageEnNature
            | FormeSaisie::Rappel
            | FormeSaisie::Mention
            | FormeSaisie::MajorationDHeures => &[],
        }
    }

    /// LE RANG DE LA COLONNE de la cle `c` sur une ligne de cette forme : celui de la cle (`Cle::colonne`), sauf sur
    /// l'abonnement de transport, qui se lit comme une ligne de cachet : sa part remboursee sous la quantite, son prix
    /// sous le taux.
    pub fn colonne(self, c: Cle) -> Option<usize> {
        match (self, c) {
            (FormeSaisie::Abonnement, Cle::TauxMajoration) => Cle::Quantite.colonne(),
            (FormeSaisie::Abonnement, Cle::Base) => Cle::Taux.colonne(),
            _ => c.colonne(),
        }
    }

    /// UN FRAIS DONT LA PAIE SE FAIT SANS JOURS : ses jours ne font ni le contrat ni la DSN (`LignePaie::fait_des_jours`),
    /// et seule la journee a l'etranger, dont la limite est celle d'un jour, refuse sans eux (`crate::journees_a_l_etranger`).
    pub fn frais_sans_jours_exiges(self) -> bool {
        matches!(self, FormeSaisie::Frais | FormeSaisie::FraisALimiteSeule | FormeSaisie::FraisSansLieu)
    }
}

/// UNE LIGNE TELLE QUE L'APPELANT LA DONNE (la page, un LLM : le changement de la case `lignes`, `carte::Changement`) :
/// sa rubrique et les valeurs qu'elle dit, chacune une `Cle` lue a son type (absente : `None` ; `null` : une case vide).
/// Une cle inconnue ou repetee refuse a la lecture ; les cles que la rubrique demande se verifient a la porte
/// (`LigneDonnee::ranger`), avec le catalogue.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LigneDonnee {
    pub rubrique: Option<CodeDeRubrique>,
    pub quantite: Option<Option<QuantiteDeLigne>>,
    pub taux: Option<Option<MontantUnitaire>>,
    pub heures: Option<Option<HeuresParUnite>>,
    pub base: Option<Option<Montant>>,
    pub taux_majoration: Option<Option<Taux>>,
    pub montant: Option<Option<Montant>>,
    pub genre: Option<Option<AutreElementDeRevenuBrut>>,
    pub territoire: Option<Option<TerritoireHorsMetropole>>,
    pub pays: Option<Option<droit::missions::LieuDeMission>>,
    pub affectation: Option<Option<PalierDAffectation>>,
    pub cases: Option<Vec<CaseCochee>>,
    pub lieu: Option<Option<String>>,
    pub dates: Option<Vec<DateDeLigne>>,
    pub planning: Option<Vec<DateDeLigne>>,
    pub majore: Option<Option<Par<Montant, Heures>>>,
    pub mois_rappele: Option<Option<MoisRappele>>,
}

impl<'de> Deserialize<'de> for LigneDonnee {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<LigneDonnee, D::Error> {
        struct Visiteur;
        impl<'de> serde::de::Visitor<'de> for Visiteur {
            type Value = LigneDonnee;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("une ligne de paie : {\"rubrique\": …, et les valeurs que sa rubrique demande}")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<LigneDonnee, A::Error> {
                /// Une valeur posee une fois : une cle repetee refuse.
                fn une<T, E: serde::de::Error>(case: &mut Option<T>, v: T, cle: Cle) -> Result<(), E> {
                    if case.is_some() {
                        return Err(E::custom(format!("la clé {} est répétée", cle.nom())));
                    }
                    *case = Some(v);
                    Ok(())
                }
                /// Un nombre, ou `null`.
                struct Nombre<G>(Option<G>);
                impl<'de, G: socle::grandeurs::Grandeur> Deserialize<'de> for Nombre<G> {
                    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Nombre<G>, D::Error> {
                        socle::grandeurs::lu::nombre_ou_texte::option::deserialize(d).map(Nombre)
                    }
                }
                /// Une liste, ou `null` : vide.
                struct ListeOuVide<T>(Vec<T>);
                impl<'de, T: Deserialize<'de>> Deserialize<'de> for ListeOuVide<T> {
                    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<ListeOuVide<T>, D::Error> {
                        // Une liste vide et une liste absente disent la meme chose : aucune date, aucune case.
                        Ok(ListeOuVide(match Option::<Vec<T>>::deserialize(d)? {
                            Some(l) => l,
                            None => Vec::new(),
                        }))
                    }
                }
                let mut l = LigneDonnee::default();
                // La cle se lit en texte, puis en `Cle` : le chemin d'un refus nomme la cle fautive (une enumeration lue
                // en cle de table ne s'y nomme pas).
                while let Some(nom) = m.next_key::<String>()? {
                    let cle = Cle::deserialize(serde::de::value::StrDeserializer::<A::Error>::new(&nom))?;
                    match cle {
                        Cle::Rubrique => une(&mut l.rubrique, m.next_value::<CodeDeRubrique>()?, cle)?,
                        Cle::Quantite => une(&mut l.quantite, m.next_value::<Option<QuantiteDeLigne>>()?, cle)?,
                        Cle::Taux => une(&mut l.taux, m.next_value::<Nombre<_>>()?.0, cle)?,
                        Cle::Heures => une(&mut l.heures, m.next_value::<Nombre<_>>()?.0, cle)?,
                        Cle::Base => une(&mut l.base, m.next_value::<Nombre<_>>()?.0, cle)?,
                        Cle::TauxMajoration => une(&mut l.taux_majoration, m.next_value::<Nombre<_>>()?.0, cle)?,
                        Cle::Montant => une(&mut l.montant, m.next_value::<Nombre<_>>()?.0, cle)?,
                        Cle::Genre => une(&mut l.genre, m.next_value::<Option<AutreElementDeRevenuBrut>>()?, cle)?,
                        Cle::Territoire => une(&mut l.territoire, m.next_value::<Option<TerritoireHorsMetropole>>()?, cle)?,
                        Cle::Pays => une(&mut l.pays, m.next_value::<Option<droit::missions::LieuDeMission>>()?, cle)?,
                        Cle::Affectation => une(&mut l.affectation, m.next_value::<Option<PalierDAffectation>>()?, cle)?,
                        Cle::Cases => une(&mut l.cases, m.next_value::<ListeOuVide<CaseCochee>>()?.0, cle)?,
                        Cle::Lieu => une(&mut l.lieu, m.next_value::<Option<String>>()?, cle)?,
                        Cle::Dates => une(&mut l.dates, m.next_value::<ListeOuVide<DateDeLigne>>()?.0, cle)?,
                        Cle::Planning => une(&mut l.planning, m.next_value::<ListeOuVide<DateDeLigne>>()?.0, cle)?,
                        Cle::Majore => une(&mut l.majore, m.next_value::<Nombre<_>>()?.0, cle)?,
                        Cle::MoisRappele => une(&mut l.mois_rappele, m.next_value::<Option<MoisRappele>>()?, cle)?,
                    }
                }
                Ok(l)
            }
        }
        d.deserialize_map(Visiteur)
    }
}

/// Elle s'ecrit comme elle se lit : chaque cle qu'elle dit, ses grandeurs en nombre (une route qui rend la charge
/// d'`enregistrer-saisie`, `carte::Changement::qui_font`).
impl Serialize for LigneDonnee {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        /// Un nombre, ou `null`.
        struct Nombre<'a, G>(&'a Option<G>);
        impl<G: socle::grandeurs::Grandeur> Serialize for Nombre<'_, G> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                socle::grandeurs::ecrit::nombre_json::option::serialize(self.0, s)
            }
        }
        let mut m = s.serialize_map(None)?;
        if let Some(x) = &self.rubrique {
            m.serialize_entry(Cle::Rubrique.nom(), x)?;
        }
        if let Some(x) = &self.quantite {
            m.serialize_entry(Cle::Quantite.nom(), x)?;
        }
        if let Some(x) = &self.taux {
            m.serialize_entry(Cle::Taux.nom(), &Nombre(x))?;
        }
        if let Some(x) = &self.heures {
            m.serialize_entry(Cle::Heures.nom(), &Nombre(x))?;
        }
        if let Some(x) = &self.base {
            m.serialize_entry(Cle::Base.nom(), &Nombre(x))?;
        }
        if let Some(x) = &self.taux_majoration {
            m.serialize_entry(Cle::TauxMajoration.nom(), &Nombre(x))?;
        }
        if let Some(x) = &self.montant {
            m.serialize_entry(Cle::Montant.nom(), &Nombre(x))?;
        }
        if let Some(x) = &self.genre {
            m.serialize_entry(Cle::Genre.nom(), x)?;
        }
        if let Some(x) = &self.territoire {
            m.serialize_entry(Cle::Territoire.nom(), x)?;
        }
        if let Some(x) = &self.pays {
            m.serialize_entry(Cle::Pays.nom(), x)?;
        }
        if let Some(x) = &self.affectation {
            m.serialize_entry(Cle::Affectation.nom(), x)?;
        }
        if let Some(x) = &self.cases {
            m.serialize_entry(Cle::Cases.nom(), x)?;
        }
        if let Some(x) = &self.lieu {
            m.serialize_entry(Cle::Lieu.nom(), x)?;
        }
        if let Some(x) = &self.dates {
            m.serialize_entry(Cle::Dates.nom(), x)?;
        }
        if let Some(x) = &self.planning {
            m.serialize_entry(Cle::Planning.nom(), x)?;
        }
        if let Some(x) = &self.majore {
            m.serialize_entry(Cle::Majore.nom(), &Nombre(x))?;
        }
        if let Some(x) = &self.mois_rappele {
            m.serialize_entry(Cle::MoisRappele.nom(), x)?;
        }
        m.end()
    }
}

impl LignePaie {
    /// LA LIGNE TELLE QU'UN APPELANT LA DONNE (`LigneDonnee`), celle que sa porte range en elle (`LigneDonnee::ranger`) :
    /// chaque cle de sa forme, et une cle facultative (`Cle::facultative`) seulement quand elle dit quelque chose. Une
    /// ligne que le moteur pose (composee, retenue ou indemnite d'un arret, maintien) ne se donne pas : `None`. `regle` :
    /// celle que suit sa rubrique (`droit::catalogue::Regles::de`).
    pub fn donnee(&self, regle: &RegleDeRubrique) -> Option<LigneDonnee> {
        let texte = |x: &Option<String>| x.clone().map(Some);
        let jours = |x: &Vec<DateDeLigne>| (!x.is_empty()).then(|| x.clone());
        Some(match self {
            LignePaie::Mention(l) => LigneDonnee {
                rubrique: Some(l.rubrique.clone()),
                quantite: Some(l.quantite),
                dates: jours(&l.dates),
                planning: jours(&l.planning),
                ..LigneDonnee::default()
            },
            LignePaie::MajorationDHeures(l) => LigneDonnee {
                rubrique: Some(l.rubrique.clone()),
                quantite: Some(l.quantite),
                taux_majoration: Some(l.taux_majoration),
                majore: l.majore.map(Some),
                dates: jours(&l.dates),
                planning: jours(&l.planning),
                ..LigneDonnee::default()
            },
            LignePaie::Unites(l) => LigneDonnee {
                rubrique: Some(l.rubrique.clone()),
                quantite: Some(l.quantite),
                taux: Some(l.taux),
                lieu: texte(&l.lieu),
                dates: jours(&l.dates),
                planning: jours(&l.planning),
                ..LigneDonnee::default()
            },
            LignePaie::UnitesEtHeures(l) => LigneDonnee {
                rubrique: Some(l.rubrique.clone()),
                quantite: Some(l.quantite),
                taux: Some(l.taux),
                // Celles que ses jours font ne se donnent pas sur elle : ses jours les disent.
                heures: Some(l.heures_ecrites()),
                lieu: texte(&l.lieu),
                dates: jours(&l.dates),
                planning: jours(&l.planning),
                ..LigneDonnee::default()
            },
            LignePaie::Frais(l) => LigneDonnee {
                rubrique: Some(l.rubrique.clone()),
                quantite: Some(l.quantite),
                // L'indemnite kilometrique n'a pas de taux (`FormeSaisie::FraisAuBareme`) : celui qu'une ligne ecrite
                // avant porte ne dit plus rien.
                taux: (*regle != crate::INDEMNITE_KILOMETRIQUE).then_some(l.taux),
                territoire: l.territoire.map(Some),
                // Le pays est une case d'une journee a l'etranger, et d'elle seule (`FormeSaisie::JourneeALEtranger`).
                pays: (*regle == crate::JOURNEE_A_L_ETRANGER).then(|| l.pays.clone()),
                affectation: l.affectation.map(Some),
                cases: (!l.cases.is_empty()).then(|| l.cases.clone()),
                lieu: texte(&l.lieu),
                dates: jours(&l.dates),
                planning: jours(&l.planning),
                ..LigneDonnee::default()
            },
            LignePaie::Pourcentage(l) => LigneDonnee { rubrique: Some(l.rubrique.clone()), base: Some(l.base), taux_majoration: Some(l.taux_majoration), ..LigneDonnee::default() },
            LignePaie::Montant(l) => LigneDonnee { rubrique: Some(l.rubrique.clone()), montant: Some(l.montant), ..LigneDonnee::default() },
            LignePaie::AvantageEnNature(l) => LigneDonnee { rubrique: Some(l.rubrique.clone()), montant: Some(l.montant), genre: Some(l.genre.clone()), ..LigneDonnee::default() },
            LignePaie::Rappel(l) => LigneDonnee { rubrique: Some(l.rubrique.clone()), mois_rappele: Some(l.mois_rappele.clone()), montant: Some(l.montant_verse()), ..LigneDonnee::default() },
            LignePaie::Composee(_) | LignePaie::RetenueArret(_) | LignePaie::IndemniteJournaliere(_) | LignePaie::Maintien(_) => return None,
        })
    }
}

impl LigneDonnee {
    /// Les cles qu'elle dit, dans l'ordre de `Cle`.
    /// UNE LIGNE NEUVE DE LA RUBRIQUE `r` : chaque cle que sa forme demande (`FormeSaisie::cles`), vide (`null`, ou
    /// aucun jour), comme la page donne une ligne qu'on vient d'ajouter. Une rubrique que le moteur pose lui-meme ne se
    /// saisit pas : le refus de `ranger` le dit.
    pub fn neuve(r: &droit::catalogue::Rubrique) -> R<LigneDonnee> {
        let Some(forme) = FormeSaisie::de(r)? else {
            return Err(socle::refus!("« {} » ne se saisit pas : le moteur la pose lui-même.", r.libelle));
        };
        let mut l = LigneDonnee { rubrique: Some(r.code.clone()), ..LigneDonnee::default() };
        for c in forme.cles() {
            match c {
                Cle::Rubrique => {}
                Cle::Quantite => l.quantite = Some(None),
                Cle::Taux => l.taux = Some(None),
                Cle::Heures => l.heures = Some(None),
                Cle::Base => l.base = Some(None),
                Cle::TauxMajoration => l.taux_majoration = Some(None),
                Cle::Montant => l.montant = Some(None),
                Cle::Genre => l.genre = Some(None),
                Cle::Territoire => l.territoire = Some(None),
                Cle::Pays => l.pays = Some(None),
                Cle::Affectation => l.affectation = Some(None),
                Cle::Cases => l.cases = Some(Vec::new()),
                Cle::Lieu => l.lieu = Some(None),
                Cle::Dates => l.dates = Some(Vec::new()),
                Cle::Planning => l.planning = Some(Vec::new()),
                Cle::Majore => l.majore = Some(None),
                Cle::MoisRappele => l.mois_rappele = Some(None),
            }
        }
        Ok(l)
    }

    /// La cle `c` est-elle dite vide : `null`, ou aucun jour, aucune case ?
    fn vide(&self, c: Cle) -> bool {
        match c {
            Cle::Rubrique => self.rubrique.is_none(),
            Cle::Quantite => self.quantite.is_some_and(|v| v.is_none()),
            Cle::Taux => self.taux.is_some_and(|v| v.is_none()),
            Cle::Heures => self.heures.is_some_and(|v| v.is_none()),
            Cle::Base => self.base.is_some_and(|v| v.is_none()),
            Cle::TauxMajoration => self.taux_majoration.is_some_and(|v| v.is_none()),
            Cle::Montant => self.montant.is_some_and(|v| v.is_none()),
            Cle::Genre => self.genre.as_ref().is_some_and(Option::is_none),
            Cle::Territoire => self.territoire.as_ref().is_some_and(Option::is_none),
            Cle::Pays => self.pays.as_ref().is_some_and(Option::is_none),
            Cle::Affectation => self.affectation.as_ref().is_some_and(Option::is_none),
            Cle::Cases => self.cases.as_ref().is_some_and(Vec::is_empty),
            Cle::Lieu => self.lieu.as_ref().is_some_and(Option::is_none),
            Cle::Dates => self.dates.as_ref().is_some_and(Vec::is_empty),
            Cle::Planning => self.planning.as_ref().is_some_and(Vec::is_empty),
            Cle::Majore => self.majore.is_some_and(|v| v.is_none()),
            Cle::MoisRappele => self.mois_rappele.as_ref().is_some_and(Option::is_none),
        }
    }

    fn dites(&self) -> Vec<Cle> {
        let mut out = Vec::new();
        let mut si = |dite: bool, c: Cle| {
            if dite {
                out.push(c);
            }
        };
        si(self.rubrique.is_some(), Cle::Rubrique);
        si(self.quantite.is_some(), Cle::Quantite);
        si(self.taux.is_some(), Cle::Taux);
        si(self.heures.is_some(), Cle::Heures);
        si(self.base.is_some(), Cle::Base);
        si(self.taux_majoration.is_some(), Cle::TauxMajoration);
        si(self.montant.is_some(), Cle::Montant);
        si(self.genre.is_some(), Cle::Genre);
        si(self.territoire.is_some(), Cle::Territoire);
        si(self.pays.is_some(), Cle::Pays);
        si(self.affectation.is_some(), Cle::Affectation);
        si(self.cases.is_some(), Cle::Cases);
        si(self.lieu.is_some(), Cle::Lieu);
        si(self.dates.is_some(), Cle::Dates);
        si(self.planning.is_some(), Cle::Planning);
        si(self.majore.is_some(), Cle::Majore);
        si(self.mois_rappele.is_some(), Cle::MoisRappele);
        out
    }

    /// LE JOUR OU SA RUBRIQUE SE LIT : son premier jour (ses dates, puis son planning), sinon le dernier jour de `mois`,
    /// celui de la carte.
    pub fn jour(&self, mois: Mois) -> Jour {
        let premier = self.dates.iter().chain(self.planning.iter()).flatten().next();
        match premier {
            Some(d) => d.jour(),
            None => mois.dernier_jour(),
        }
    }

    /// LA LIGNE RANGEE DANS SA FORME (`FormeSaisie::de` de sa rubrique `r`, lue au catalogue a son jour, `jour`) : elle
    /// dit exactement les cles que cette forme demande, sinon le refus dit lesquelles donner et lesquelles retirer.
    pub fn ranger(self, r: &droit::catalogue::Rubrique) -> R<LignePaie> {
        let Some(forme) = FormeSaisie::de(r)? else {
            return Err(socle::refus!("« {} » ne se saisit pas : le moteur la pose lui-même. Retirez la ligne.", r.libelle));
        };
        let voulues = forme.cles();
        let dites = self.dites();
        // La quantite d'une ligne qui se compte jour par jour peut se taire : elle est alors la somme de ses jours
        // (`LignePaie::jours_tenus`).
        let se_tait = |c: &Cle| *c == Cle::Quantite && QuantiteDeLigne::se_compte_par_jour(r.unite);
        let manquent: Vec<&str> = voulues.iter().filter(|c| !c.facultative() && !se_tait(c) && !dites.contains(c)).map(|c| c.nom()).collect();
        // Une cle que la forme n'a pas, mais vide (`null`, aucun jour, aucune case), ne dit rien : une ligne lue et renvoyee
        // telle quelle passe (la fiche d'`enregistrer-saisie` le promet) ; une valeur, elle, se refuse.
        let de_trop: Vec<&str> = dites.iter().filter(|c| !voulues.contains(c) && !forme.gardees().contains(c) && !forme.calculees().contains(c) && !self.vide(**c)).map(|c| c.nom()).collect();
        if !manquent.is_empty() || !de_trop.is_empty() {
            let liste = |l: &[&str]| l.iter().map(|c| format!("« {} »", c)).collect::<Vec<_>>().join(", ");
            let mut quoi = Vec::new();
            if !manquent.is_empty() {
                quoi.push(format!("donnez {} (null tant que la case est vide)", liste(&manquent)));
            }
            if !de_trop.is_empty() {
                quoi.push(format!("retirez {}", liste(&de_trop)));
            }
            return Err(socle::refus!(
                "la ligne « {} » dit {} : {}.",
                r.libelle,
                liste(&voulues.iter().map(|c| c.nom()).collect::<Vec<_>>()),
                quoi.join(" ; ")
            ));
        }
        // Une case vide s'ecrit `null`, jamais un texte vide.
        if self.lieu.as_ref().is_some_and(|t| t.as_ref().is_some_and(|t| t.trim().is_empty())) {
            return Err(socle::refus!("la ligne « {} » : « {} » est vide ; écrivez null.", r.libelle, Cle::Lieu.nom()));
        }
        // Sa quantite se dit dans l'unite de sa rubrique : la porte la range la, une fois.
        if let Some(Some(q)) = self.quantite {
            if q.unite() != r.unite {
                if QuantiteDeLigne::cle(r.unite).is_none() {
                    return Err(socle::refus!("la ligne « {} » : sa rubrique est en pourcentage, elle dit sa base et son pourcentage.", r.libelle));
                }
                return Err(socle::refus!("la ligne « {} » : sa quantité se dit dans l'unité de sa rubrique ({}).", r.libelle, r.unite));
            }
        }
        let rubrique = r.code.clone();
        // Chaque cle obligatoire est dite (la verification vient d'etre faite) ; une facultative absente est vide.
        fn dit<G>(x: Option<Option<G>>) -> Option<G> {
            x.flatten()
        }
        let jours = |x: Option<Vec<DateDeLigne>>| x.into_iter().flatten().collect::<Vec<_>>();
        let texte = |x: Option<Option<String>>| x.flatten();
        Ok(match forme {
            FormeSaisie::Unites => LignePaie::Unites(Unites {
                rubrique,
                quantite: dit(self.quantite),
                taux: dit(self.taux),
                lieu: texte(self.lieu),
                dates: jours(self.dates),
                planning: jours(self.planning),
            }),
            // Ses heures, sur la ligne et sur ses jours telles qu'il les dit : elles se tiennent a leur place une fois ses
            // jours ranges (`LignePaie::heures_saisies`, `LignePaie::heures_tenues`).
            FormeSaisie::UnitesEtHeures => LignePaie::UnitesEtHeures(UnitesEtHeures {
                rubrique,
                quantite: dit(self.quantite),
                taux: dit(self.taux),
                heures: dit(self.heures),
                lieu: texte(self.lieu),
                dates: jours(self.dates),
                planning: jours(self.planning),
            }),
            // UN FRAIS coche jour par jour les cases que sa rubrique se coche ainsi (`frais_coches_par_jour`). Celles qu'il
            // dit sur la ligne (`cases` : une ligne sans jour, ou un appelant qui la donne telle qu'elle s'ecrivait avant)
            // valent pour chacun de ses jours, et s'y ecrivent ; une ligne sans jour les garde.
            FormeSaisie::Frais | FormeSaisie::FraisALimiteSeule | FormeSaisie::JourneeALEtranger => {
                let du_jour = frais_coches_par_jour(&r.regle());
                let (mut dates, mut planning) = (jours(self.dates), jours(self.planning));
                let mut cases = self.cases.into_iter().flatten().collect::<Vec<_>>();
                let a_porter: Vec<CaseCochee> = cases.iter().filter(|k| du_jour.contains(k)).copied().collect();
                if !a_porter.is_empty() && !(dates.is_empty() && planning.is_empty()) {
                    for d in dates.iter_mut().chain(planning.iter_mut()) {
                        *d = d.cochant(&a_porter);
                    }
                    cases.retain(|k| !du_jour.contains(k));
                }
                cases.sort();
                cases.dedup();
                LignePaie::Frais(Frais {
                    rubrique,
                    quantite: dit(self.quantite),
                    taux: dit(self.taux),
                    territoire: self.territoire.flatten(),
                    pays: self.pays.flatten(),
                    affectation: self.affectation.flatten(),
                    cases,
                    lieu: texte(self.lieu),
                    dates,
                    planning,
                    marques: Marques::default(),
                })
            }
            FormeSaisie::FraisSansLieu => LignePaie::Frais(Frais {
                rubrique,
                quantite: dit(self.quantite),
                taux: dit(self.taux),
                territoire: None,
                pays: None,
                affectation: None,
                cases: Vec::new(),
                lieu: texte(self.lieu),
                dates: jours(self.dates),
                planning: jours(self.planning),
                marques: Marques::default(),
            }),
            // L'indemnite kilometrique ne dit que ses kilometres : le moteur en paie le bareme (`crate::kilometres_au_bareme`).
            FormeSaisie::FraisAuBareme => LignePaie::Frais(Frais {
                rubrique,
                quantite: dit(self.quantite),
                taux: None,
                territoire: None,
                pays: None,
                affectation: None,
                cases: Vec::new(),
                lieu: texte(self.lieu),
                dates: Vec::new(),
                planning: Vec::new(),
                marques: Marques::default(),
            }),
            FormeSaisie::Pourcentage | FormeSaisie::Abonnement => LignePaie::Pourcentage(EnPourcentage { rubrique, base: dit(self.base), taux_majoration: dit(self.taux_majoration) }),
            FormeSaisie::Montant => LignePaie::Montant(AuMontant { rubrique, montant: dit(self.montant) }),
            FormeSaisie::AvantageEnNature => LignePaie::AvantageEnNature(AvantageEnNature { rubrique, montant: dit(self.montant), genre: self.genre.flatten() }),
            // Ce qu'un rappel verse est plus que zero : la porte le lit dans son type, ici, une fois.
            FormeSaisie::Rappel => {
                let montant = dit(self.montant).map(StrictementPositif::lue).transpose().map_err(|e| socle::refus!("la ligne « {} » : {}.", r.libelle, e))?;
                LignePaie::Rappel(RappelDeSalaire { rubrique, mois_rappele: dit(self.mois_rappele), montant })
            }
            FormeSaisie::Mention => LignePaie::Mention(Mention { rubrique, quantite: dit(self.quantite), dates: jours(self.dates), planning: Vec::new() }),
            FormeSaisie::MajorationDHeures => LignePaie::MajorationDHeures(MajorationDHeures {
                rubrique,
                quantite: dit(self.quantite),
                taux_majoration: dit(self.taux_majoration),
                majore: dit(self.majore),
                dates: jours(self.dates),
                planning: Vec::new(),
            }),
        })
    }
}

/// LES LIGNES QU'UN APPELANT DONNE A UNE CARTE DE `mois`, RANGEES (`LigneDonnee::ranger`) : chacune sa rubrique lue au
/// catalogue de la compagnie (`catalogues`) a son jour (`LigneDonnee::jour`), ses jours ranges par le mois de la carte
/// (`LignePaie::jours_ranges` : l'appelant peut tous les donner dans `dates`). Le premier refus nomme le salarie
/// (`qui`) et la ligne ; rien ne s'ecrit.
pub fn ranger(catalogues: &droit::catalogue::Catalogues, mois: Mois, lignes: Vec<LigneDonnee>, qui: &str) -> R<Vec<LignePaie>> {
    ranger_au(catalogues, mois, lignes, qui, |_| Ok(mois))
}

/// LES LIGNES QU'UN APPELANT DONNE A UNE CARTE DE L'ECRAN DE `mois`, RANGEES AU MOIS OU LA CARTE VIT (`ranger`, au mois
/// que dit `stock::mois_des_jours` de ces lignes et du debut `debut` qu'elle dit) : une carte dont tous les jours sont
/// dans un mois suivant y passe, et ces jours y sont ses jours joues. La quantite d'une ligne est celle que l'appelant
/// donne et que ses jours disent (`LignePaie::jours_tenus`), sans rien d'autre : la page renvoie celle qu'elle montre.
pub fn ranger_a_leur_mois(catalogues: &droit::catalogue::Catalogues, stock: &crate::stock::Stock, mois: Mois, debut: Option<Jour>, lignes: Vec<LigneDonnee>, qui: &str) -> R<Vec<LignePaie>> {
    ranger_au(catalogues, mois, lignes, qui, |formees| Ok(stock.mois_des_jours(mois, debut, formees)))
}

/// CE QUE LA REPONSE QUI ECRIT UNE CARTE DIT DES HEURES QU'ELLE N'ECRIT PAS : celles que sa charge disait sur un des jours
/// `jours` d'un mois suivant le mois `vit` ou la carte vit (`carte::Changements::jours_aux_heures`). Un tel jour ne porte
/// pas d'heures (`UnitesEtHeures::tenue`) : rien ne s'en refuse, et la phrase dit ou elles se saisiront. `None` : aucune.
pub fn heures_qui_ne_s_ecrivent_pas(jours: &[Jour], vit: Mois) -> Option<String> {
    let mut a_venir: Vec<Jour> = jours.iter().copied().filter(|j| j.mois_civil() > vit).collect();
    a_venir.sort();
    a_venir.dedup();
    let dits: Vec<String> = a_venir.iter().map(Jour::en_bref).collect();
    match dits.as_slice() {
        [] => None,
        [un] => Some(format!("Les heures dites le {} ne s'écrivent pas : elles se saisissent sur la carte de son mois.", un)),
        plusieurs => Some(format!("Les heures dites les {} ne s'écrivent pas : elles se saisissent sur la carte de leur mois.", plusieurs.join(", "))),
    }
}

/// Les lignes `lignes` d'une carte de l'ecran de `mois`, chacune dans sa forme, puis leurs jours ranges au mois ou la
/// carte vit, que `au` dit de ces lignes (`LignePaie::jours_ranges`) : leurs heures s'y saisissent
/// (`LignePaie::heures_saisies`), leur quantite s'y tient avec leurs jours (`LignePaie::jours_tenus`), et leurs heures
/// encore (`LignePaie::heures_tenues`).
fn ranger_au(catalogues: &droit::catalogue::Catalogues, mois: Mois, lignes: Vec<LigneDonnee>, qui: &str, au: impl FnOnce(&[LignePaie]) -> R<Mois>) -> R<Vec<LignePaie>> {
    let dans_la_ligne = |i: usize| move |m: Echec| m.reformuler(|p| format!("{} : sa ligne {} : {} Rien n'est écrit.", qui, i + 1, p));
    let mut lues = Vec::new();
    let mut formees = Vec::new();
    for (i, l) in lignes.into_iter().enumerate() {
        let Some(code) = l.rubrique.clone() else {
            return Err(dans_la_ligne(i)(socle::refus!("elle dit sa rubrique (« rubrique »).")));
        };
        let r = catalogues.rubrique_a_saisir(&code, &l.jour(mois)).map_err(dans_la_ligne(i))?;
        formees.push(l.clone().ranger(&r).map_err(dans_la_ligne(i))?);
        lues.push((l, r));
    }
    let vit = au(&formees)?;
    let mut out = Vec::new();
    for (i, (l, r)) in lues.into_iter().enumerate() {
        // La quantite donnee (absente, `null` ou dite) et ce que disent ses jours se tiennent (`LignePaie::jours_tenus`).
        let donnee = l.quantite;
        let saisie = l.ranger(&r).map_err(dans_la_ligne(i))?.jours_ranges(vit).heures_saisies(&r).map_err(dans_la_ligne(i))?;
        let tenue = saisie.jours_tenus(donnee, &r).and_then(|x| x.heures_tenues(&r)).map_err(dans_la_ligne(i))?;
        out.push(tenue);
    }
    Ok(out)
}
