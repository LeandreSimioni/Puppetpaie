//! LES ECARTS DE CALCUL D'UN ENGAGEMENT IMPORTE : ce que ce moteur aurait calcule de la saisie qu'un autre logiciel a
//! payee, compare ligne a ligne a ce que son bulletin imprime. Le but est de voir ou deux logiciels lisent les textes
//! autrement ; l'engagement importe ne change pas (il se lit, il ne se recalcule pas : `importe`), et la paie calculee
//! ici ne s'ecrit nulle part dans la compagnie (l'atelier la lit, `calculee`, pour les bulletins d'une fictive).
//!
//! LA SAISIE REFAITE : le salarie (sa fiche, a la date de la periode ; le statut, la qualite de cadre et l'emploi que
//! le bulletin imprime passent devant les siens), le spectacle que le bulletin nomme (aucun, quand ses pieces n'en
//! designent pas : `PourLaComparaison`), la nature du contrat importe (`importe::Importe::nature`), les lignes de remuneration que le
//! bulletin imprime, par leur rubrique du catalogue (quantite, taux, heures), aux jours qu'il dit travailles (a defaut,
//! autant de jours de sa periode qu'il en compte : `refaire`), payee le
//! jour du versement. UN CONTRAT PAYE AU MOIS a ses dates (`Importe::contrat_de_la_paie`), son motif de recours
//! (`Importe::motif_recours`), et son salaire mensuel et ses heures par mois dans les cases de sa carte : le salaire que
//! sa ligne de salaire imprime, les heures que la DSN declare pour le contrat, sinon celles que le bulletin imprime
//! (`salaire_et_heures`, d'un mois paye entier : `contrat_au_mois`) ; ses autres lignes, hors repas et nuitees, ne se
//! lisent pas sur un bulletin, et sa paie ne se refait pas. Elle se calcule comme la validation la calculerait (`charger_donnees`), avec les baremes et la
//! configuration a la date de la periode ; une compagnie qui n'a pas encore pose son taux AT/MP de l'annee lit celui que
//! le bulletin applique (`Contexte::avec_le_taux_atmp_lu`).
//!
//! LA COMPARAISON, PAR COTISATION : chaque ligne de cotisation du bulletin importe porte la cotisation que l'import lui a
//! donnee (`cotisation`, par son libelle) ; chaque ligne de la paie calculee, la sienne (`cotisation_de`).
//! Plusieurs lignes d'une meme cotisation s'additionnent (les tranches de l'Apec, les contributions de « Autres charges
//! dues par l'employeur ») ; leur base et leurs taux ne se comparent que quand chaque cote n'en a qu'une. Un bulletin au
//! modele de l'arrete du 25/02/2016 (art. 3) range la caisse des Conges Spectacles dans « Autres charges dues par
//! l'employeur » et la CET dans « Retraite complementaire, CEG et CET T1 » : quand le bulletin importe ne les imprime
//! pas a part, les notres y entrent aussi (`REPLIS`). Thalie Sante n'a pas d'entree dans la table de lecture des
//! bulletins (`bulletins-lecture-base.json`) : la notre se compare toujours dans « Autres » (`REPLIS`). Un montant
//! compare a l'arrondi de chaque ligne pres (1 centime par ligne additionnee), un taux a la milliemes de point pres (le
//! bulletin en imprime trois decimales).
//!
//! LES LIGNES D'ABORD, UNE A UNE (`lignes_imprimees`), toujours, avec ce que le bulletin imprime ; toute la paie ensuite,
//! quand elle se refait, pour ce qu'une ligne seule ne dit pas. Chaque difference part une fois (`une_fois`).
//!
//! CE QUI EMPECHE DE REFAIRE TOUTE LA PAIE (regle 1) : une periode dont le logiciel ne livre pas le bareme, ou la couche de la
//! convention (`droit::contexte::RienDeLivre` ; avant `COMPAREE_TOUJOURS_DES`, cela ne se dit pas), une ligne de remuneration soumise sans rubrique, une saisie que le calcul refuse (une fiche incomplete). Une
//! paie sans bulletin (la DSN seule ne porte pas ses lignes) n'est pas une comparaison.
//!
//! CE QUI SE REND NE DESIGNE PERSONNE : la cotisation, les libelles, la grandeur, les deux taux et l'ecart RELATIF d'une
//! base ou d'un montant (jamais le montant), la periode, la nature et le statut.

use std::collections::BTreeMap;

use droit::fiche::Lue as _;
use droit::natures::NatureDeContrat;
use crate::variables::VariablesDeLaCompagnie;


use crate::calcul::LigneCotisation;
use droit::forme_bareme::{
    IdDeCotisation, APEC_T1, APEC_T2, ATMP, AUTRES_1, AUTRES_2, AUTRES_3, AUTRES_4, CCN, CET, CONGES_SPEC, FCAP, PARITARISME, PREVOYANCE, RETRAITE_T1, THALIE, THALIE_TB, VERSEMENT_MOBILITE, VERSEMENT_MOBILITE_ADDITIONNEL, VERSEMENT_MOBILITE_REGIONAL, FORFAIT_SOCIAL, CONTRIBUTION_DE_RUPTURE,
};
use crate::ecarts_connus::Constat;
use crate::lignes_imprimees::{self, LignesLues, Situation};
use droit::taux_connus::TauxConnus;
use crate::importe::{CotisationImprimee, Importe, LogicielDUnBulletin, PaieVersee};
use droit::contexte::{Contexte, LuDeLaCompagnie};
use socle::date::Jour;
use std::sync::Arc;
use socle::echec::{de_cote, refus, Echec, R};
use socle::fichiers::{Empreinte, EmpreinteCourte};
use socle::mois::Mois;
use socle::grandeurs::{Coefficient, Heures, Montant, MontantUnitaire, Taux};

/// Ce que l'on compare d'une ligne, et qui differe (`MesureDeLEcart::ce_qui_differe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CeQuiDiffere {
    Base,
    TauxSalarie,
    TauxEmployeur,
    MontantSalarie,
    MontantEmployeur,
    /// La base, le taux et le montant de la part du salarie, ou de l'employeur, ne se tiennent pas (`lignes_imprimees`).
    CalculSalarie,
    CalculEmployeur,
    /// Le bulletin importe n'imprime pas une cotisation que ce moteur calcule.
    AbsenteDuBulletin,
    /// Le bulletin importe imprime une cotisation que ce moteur ne calcule pas.
    AbsenteDuCalcul,
}

impl CeQuiDiffere {
    pub fn code(self) -> &'static str {
        match self {
            CeQuiDiffere::Base => "base",
            CeQuiDiffere::TauxSalarie => "taux_salarie",
            CeQuiDiffere::TauxEmployeur => "taux_employeur",
            CeQuiDiffere::MontantSalarie => "montant_salarie",
            CeQuiDiffere::MontantEmployeur => "montant_employeur",
            CeQuiDiffere::CalculSalarie => "calcul_salarie",
            CeQuiDiffere::CalculEmployeur => "calcul_employeur",
            CeQuiDiffere::AbsenteDuBulletin => "absente_du_bulletin",
            CeQuiDiffere::AbsenteDuCalcul => "absente_du_calcul",
        }
    }

    pub const TOUS: [CeQuiDiffere; 9] = [
        CeQuiDiffere::Base,
        CeQuiDiffere::TauxSalarie,
        CeQuiDiffere::TauxEmployeur,
        CeQuiDiffere::MontantSalarie,
        CeQuiDiffere::MontantEmployeur,
        CeQuiDiffere::CalculSalarie,
        CeQuiDiffere::CalculEmployeur,
        CeQuiDiffere::AbsenteDuBulletin,
        CeQuiDiffere::AbsenteDuCalcul,
    ];

    /// En francais, pour un resume.
    pub fn dite(self) -> &'static str {
        match self {
            CeQuiDiffere::Base => "base",
            CeQuiDiffere::TauxSalarie => "taux salarial",
            CeQuiDiffere::TauxEmployeur => "taux employeur",
            CeQuiDiffere::MontantSalarie => "montant salarial",
            CeQuiDiffere::MontantEmployeur => "montant employeur",
            CeQuiDiffere::CalculSalarie => "part du salarié : base, taux et montant qui ne se tiennent pas",
            CeQuiDiffere::CalculEmployeur => "part de l'employeur : base, taux et montant qui ne se tiennent pas",
            CeQuiDiffere::AbsenteDuBulletin => "calculée ici, absente du bulletin importé",
            CeQuiDiffere::AbsenteDuCalcul => "sur le bulletin importé, que ce moteur ne calcule pas",
        }
    }
}

/// Ce qui differe s'ecrit par son code (`code`), et se lit de meme (une ligne des ecarts connus, sa note).
impl serde::Serialize for CeQuiDiffere {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

impl<'de> serde::Deserialize<'de> for CeQuiDiffere {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = <String as serde::Deserialize>::deserialize(d)?;
        CeQuiDiffere::TOUS.into_iter().find(|c| c.code() == texte).ok_or_else(|| serde::de::Error::custom(format!("« {} » n'est pas une grandeur d'un écart", texte)))
    }
}

/// CE QUE LA COMPARAISON D'UN BULLETIN IMPORTE NOMME, au grain ou un bulletin l'imprime : une cotisation du bareme, ou
/// un regroupement de cotisations que le modele du bulletin imprime sur une ligne (les contributions que l'employeur
/// paie seul, `autres` ; celles de la convention, `convention` ; les tranches de l'Apec, `apec`), ou un total du
/// bulletin. La cle de `cotisations` de la table de lecture des bulletins ; elle s'ecrit par son texte et se trie comme
/// lui (`as_str`).
///
/// Regroupement de la comparaison : aussi ce que la table de lecture des bulletins dit qu'une ligne de cotisation
/// imprimée est, lu à sa porte : `cotisations` de `bulletins-lecture-base.json` ; ce que la comparaison d'un bulletin
/// importé au calcul nomme, au grain où un bulletin l'imprime : une cotisation du barème
/// (`Cotisation(IdDeCotisation)`), les contributions que l'employeur paie seul (`autres`), celles de la convention
/// (`convention`), les tranches de l'Apec (`apec`), ou un total du bulletin (`Total(TotalDuBulletin)` :
/// `cotisations_salariales`, `cotisations_patronales`, `net_social`, `net_imposable`). Écrit par son texte, trié comme
/// lui ; la clé de `cotisations` de la table de lecture des bulletins. Que portent un écart, la ligne de cotisation
/// qu'un bulletin imprime (`importe::CotisationImprimee.cotisation` : la cotisation d'une paie validée, la cotisation
/// ou le regroupement d'une paie importée), l'incident d'un écart d'import, et les `regroupements` du plan comptable
/// (`autres`, `convention`, `apec` seuls, à part des `lignes`, qui ne prennent que des cotisations).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RegroupementDeComparaison {
    Cotisation(IdDeCotisation),
    Autres,
    Convention,
    Apec,
    Total(TotalDuBulletin),
}

/// Un total que le bulletin importe imprime et que la comparaison confronte au calcul.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TotalDuBulletin {
    CotisationsSalariales,
    CotisationsPatronales,
    NetSocial,
    NetImposable,
}

impl TotalDuBulletin {
    pub const TOUS: [TotalDuBulletin; 4] = [TotalDuBulletin::CotisationsSalariales, TotalDuBulletin::CotisationsPatronales, TotalDuBulletin::NetSocial, TotalDuBulletin::NetImposable];

    /// Son nom ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            TotalDuBulletin::CotisationsSalariales => "cotisations_salariales",
            TotalDuBulletin::CotisationsPatronales => "cotisations_patronales",
            TotalDuBulletin::NetSocial => "net_social",
            TotalDuBulletin::NetImposable => "net_imposable",
        }
    }

    /// Son nom en mots, tel que l'arrete du 25/02/2016 (le modele du bulletin) le nomme.
    pub fn dit(self) -> &'static str {
        match self {
            TotalDuBulletin::CotisationsSalariales => "le total des cotisations salariales",
            TotalDuBulletin::CotisationsPatronales => "le total des cotisations patronales",
            TotalDuBulletin::NetSocial => "le montant net social",
            TotalDuBulletin::NetImposable => "le net imposable",
        }
    }
}

impl RegroupementDeComparaison {
    /// Les contributions que l'employeur paie seul et que le modele du bulletin agrege dans « Autres charges dues par
    /// l'employeur » (arrete du 25/02/2016, art. 3), quand la ligne n'a pas de part salariale : `Autres`. La caisse des
    /// Conges Spectacles y va aussi au bulletin ; la comparaison ne l'y range que si le bulletin importe ne l'imprime pas
    /// a part (`REPLIS`). Thalie Sante, que la table de lecture des bulletins ne lit pas a part, s'y compare toujours.
    /// Le forfait social aussi, que l'arrete y nomme (« le forfait social »).
    pub const DE_L_EMPLOYEUR_SEUL: [IdDeCotisation; 9] =
        [AUTRES_1, AUTRES_2, AUTRES_3, AUTRES_4, VERSEMENT_MOBILITE, VERSEMENT_MOBILITE_ADDITIONNEL, VERSEMENT_MOBILITE_REGIONAL, FORFAIT_SOCIAL, CONTRIBUTION_DE_RUPTURE];
    /// Les cotisations de la convention (FNAS, FCAP, paritarisme), sur une ligne du modele : `Convention`.
    pub const DE_LA_CONVENTION: [IdDeCotisation; 3] = [CCN, FCAP, PARITARISME];
    /// Les tranches de l'Apec, sur une ligne du modele : `Apec`.
    pub const DE_L_APEC: [IdDeCotisation; 2] = [APEC_T1, APEC_T2];

    /// Son nom ecrit : la cle de la cotisation, ou celle du regroupement ou du total.
    pub fn as_str(&self) -> &str {
        match self {
            RegroupementDeComparaison::Cotisation(id) => id.as_str(),
            RegroupementDeComparaison::Autres => "autres",
            RegroupementDeComparaison::Convention => "convention",
            RegroupementDeComparaison::Apec => "apec",
            RegroupementDeComparaison::Total(t) => t.cle(),
        }
    }

    /// Celui qu'ecrit `texte` : un regroupement ou un total par son nom, sinon la cotisation de cette cle (vide, elle se
    /// refuse).
    pub fn lire(texte: &str) -> R<RegroupementDeComparaison> {
        Ok(match texte {
            "autres" => RegroupementDeComparaison::Autres,
            "convention" => RegroupementDeComparaison::Convention,
            "apec" => RegroupementDeComparaison::Apec,
            _ => match TotalDuBulletin::TOUS.iter().copied().find(|t| t.cle() == texte) {
                Some(t) => RegroupementDeComparaison::Total(t),
                None => RegroupementDeComparaison::Cotisation(IdDeCotisation::lire(texte)?),
            },
        })
    }
}

impl Ord for RegroupementDeComparaison {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(autre.as_str())
    }
}

impl PartialOrd for RegroupementDeComparaison {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl std::fmt::Display for RegroupementDeComparaison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl serde::Serialize for RegroupementDeComparaison {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for RegroupementDeComparaison {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = <String as serde::Deserialize>::deserialize(d)?;
        RegroupementDeComparaison::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

/// D'OU VIENT LE TAUX AT/MP DU CALCUL d'une comparaison : celui que la compagnie a pose pour l'annee, ou celui que le
/// bulletin importe applique (l'AT/MP n'est alors pas compare). Une liste du logiciel, ecrite `compagnie`, `bulletin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrigineDuTauxAtmp {
    Compagnie,
    Bulletin,
}

/// Un ecart sur une cotisation (ou un total : `TotalDuBulletin`).
#[derive(Clone, Debug, PartialEq)]
pub struct Ecart {
    pub cotisation: RegroupementDeComparaison,
    /// Les libelles du bulletin importe pour cette cotisation (les notres quand il ne l'imprime pas).
    pub libelles: Vec<String>,
    pub mesure: MesureDeLEcart,
}

/// CE QU'UN ECART MESURE, selon ce qui differe (sa variante le dit) : une base ou un montant, son ecart relatif, (le leur
/// - le notre) / le notre, a 4 decimales, `None` quand le notre est nul ; un taux, le notre et le leur ; une cotisation
/// d'un seul cote, rien.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MesureDeLEcart {
    Base(Option<Coefficient>),
    MontantSalarie(Option<Coefficient>),
    MontantEmployeur(Option<Coefficient>),
    TauxSalarie { notre: Taux, leur: Taux },
    TauxEmployeur { notre: Taux, leur: Taux },
    /// Un taux que le bareme ne connait pas pour cette cotisation, a cette periode (`lignes_imprimees`).
    TauxInconnu { part: droit::forme_bareme::Part, leur: Taux },
    /// La base, le taux `leur` et le montant de la ligne ne se tiennent pas ; l'ecart relatif du montant a leur produit.
    CalculDeLaLigne { part: droit::forme_bareme::Part, leur: Taux, ecart: Option<Coefficient> },
    /// Le bulletin importe n'imprime pas une cotisation que ce moteur calcule.
    AbsenteDuBulletin,
    /// Le bulletin importe imprime une cotisation que ce moteur ne calcule pas.
    AbsenteDuCalcul,
}

impl MesureDeLEcart {
    /// Ce qui differe.
    pub fn ce_qui_differe(self) -> CeQuiDiffere {
        match self {
            MesureDeLEcart::Base(_) => CeQuiDiffere::Base,
            MesureDeLEcart::MontantSalarie(_) => CeQuiDiffere::MontantSalarie,
            MesureDeLEcart::MontantEmployeur(_) => CeQuiDiffere::MontantEmployeur,
            MesureDeLEcart::TauxSalarie { .. } => CeQuiDiffere::TauxSalarie,
            MesureDeLEcart::TauxEmployeur { .. } => CeQuiDiffere::TauxEmployeur,
            MesureDeLEcart::TauxInconnu { part: droit::forme_bareme::Part::TauxSal, .. } => CeQuiDiffere::TauxSalarie,
            MesureDeLEcart::TauxInconnu { part: droit::forme_bareme::Part::TauxPat, .. } => CeQuiDiffere::TauxEmployeur,
            MesureDeLEcart::CalculDeLaLigne { part: droit::forme_bareme::Part::TauxSal, .. } => CeQuiDiffere::CalculSalarie,
            MesureDeLEcart::CalculDeLaLigne { part: droit::forme_bareme::Part::TauxPat, .. } => CeQuiDiffere::CalculEmployeur,
            MesureDeLEcart::AbsenteDuBulletin => CeQuiDiffere::AbsenteDuBulletin,
            MesureDeLEcart::AbsenteDuCalcul => CeQuiDiffere::AbsenteDuCalcul,
        }
    }
}

/// La comparaison d'une paie importee (un mois de l'engagement).
#[derive(Clone, Debug)]
pub struct Comparaison {
    /// L'empreinte de la paie (`empreinte`).
    pub empreinte: EmpreinteCourte,
    pub mois: Mois,
    /// Le logiciel que le lecteur a reconnu au bulletin ; `None` : un autre.
    pub logiciel: Option<LogicielDUnBulletin>,
    /// La nature du contrat, que l'engagement importe dit ; `None` : une piece deposee qui n'est pas d'un engagement.
    pub nature: Option<NatureDeContrat>,
    pub statut: Option<droit::fiche::Statut>,
    /// Cadre (`true`) ou non cadre, quand le bulletin le dit.
    pub cadre: Option<bool>,
    /// D'ou vient le taux AT/MP du calcul.
    pub taux_atmp: Option<OrigineDuTauxAtmp>,
    /// Les ecarts : ceux de ses lignes lues une a une (`lignes_imprimees`), et ceux que toute la paie ajoute quand elle se
    /// refait (`pas_refaite`).
    pub ecarts: Vec<Ecart>,
    /// Ce qui a empeche de refaire toute la paie ; ses lignes sont lues quand meme. `None` : elle s'est refaite, ou elle
    /// n'est pas a refaire (un bulletin depose, `d_un_bulletin`).
    pub pas_refaite: Option<NonComparee>,
    /// Les libelles du bulletin que la table de lecture ne connait pas : une cotisation, ou une ligne de remuneration
    /// soumise.
    pub non_rattachees: Vec<String>,
    /// Les ecarts connus de l'ancien logiciel sur lesquels la paie retombe exactement (`ecarts_connus`) : ce ne sont
    /// pas des ecarts, la carte de la paie importee les explique a la compagnie ; rien n'en part chez l'editeur.
    pub connus: Vec<crate::ecarts_connus::EcartConnuConstate>,
}

impl Comparaison {
    /// Ce qui l'a empechee, quand l'editeur doit le savoir (`SorteDeNonComparaison::dite_a_l_editeur`) ; ce qui n'est pas
    /// livre d'une periode d'avant `COMPAREE_TOUJOURS_DES` ne se reproche pas.
    pub fn refus_pour_l_editeur(&self) -> Option<&NonComparee> {
        self.pas_refaite.as_ref().filter(|n| n.sorte.dite_a_l_editeur() && (n.sorte != SorteDeNonComparaison::RienDeLivre || self.mois.annee() >= COMPAREE_TOUJOURS_DES))
    }

    /// LA PAIE NE S'EST PAS COMPAREE ET SE COMPARE DE NOUVEAU quand la compagnie s'ouvre : ce que sa sorte dit
    /// (`SorteDeNonComparaison::se_recompare`), et rien d'autre.
    pub fn a_refaire(&self) -> bool {
        self.pas_refaite.as_ref().is_some_and(|n| n.sorte.se_recompare())
    }
}

/// UNE PAIE IMPORTEE QUI NE SE COMPARE PAS : la sorte de sa raison (`SorteDeNonComparaison`, ce qui la regroupe d'une
/// compagnie a l'autre), et le refus qui la dit, avec les valeurs de son cas.
///
/// Paie importée qui ne se compare pas : la sorte de sa raison, tirée de l'endroit et de la classe du refus, jamais de
/// sa phrase, et le refus qui la dit ; la sorte fait le genre de son incident, sans aucune valeur du cas.
#[derive(Clone, Debug)]
pub struct NonComparee {
    pub sorte: SorteDeNonComparaison,
    pub raison: Echec,
}

/// LA SORTE DE RAISON D'UNE PAIE IMPORTEE QUI NE SE COMPARE PAS, tiree de l'endroit et de la classe du refus, jamais de
/// sa phrase : le genre de son incident (`import::ecarts`), qui ne porte aucune valeur du cas. Une liste du logiciel,
/// ecrite par son code (`code`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SorteDeNonComparaison {
    /// Le logiciel ne livre pas de quoi la calculer (`droit::contexte::RienDeLivre` : le bareme de son annee, la couche
    /// de sa convention).
    RienDeLivre,
    /// Le spectacle de la paie ne se reconnait pas : aucune fiche de spectacle ne le porte, ou son titre en designe
    /// plusieurs (`Contexte::spectacle`) ; la paie se compare quand une seule fiche le porte.
    SpectacleNonReconnu,
    /// L'effectif d'une annee manque a la compagnie (`Classe::EffectifAbsent`).
    EffectifAbsent,
    /// Le taux AT/MP de l'annee manque a la compagnie (`Classe::TauxAtmpAbsent`).
    TauxAtmpAbsent,
    /// Une autre case de la compagnie manque au calcul : son refus est d'une classe qui nomme une case d'une de ses
    /// fiches (`Classe::Manque`, `FicheRefusee`, `ValeurARedire` : sa convention, la fiche du salarie).
    CaseDeLaCompagnie,
    /// Le calcul refuse la saisie que les pieces ont donnee (un refus d'une autre classe : ce n'est pas une case de la
    /// compagnie qui manque).
    SaisieRefusee,
    /// Ce que les pieces impriment ne refait pas la saisie (une ligne sans rubrique, des jours travailles non dits, un
    /// mois paye en partie).
    PiecesInsuffisantes,
    /// Une panne (un fichier qui ne se lit pas) : ce n'est pas un manque (`Echec::dit_un_manque`).
    Panne,
}

impl SorteDeNonComparaison {
    /// UNE SORTE, UN COMPORTEMENT : la paie se compare de nouveau a chaque ouverture, d'ou que vienne son refus, sauf
    /// quand ce sont les pieces qui ne refont pas la saisie (elles ne changent pas : une piece neuve est une autre
    /// paie). Ses rapports deja notes ne se renotent pas (`import::ecarts`, le registre des rapports notes).
    pub fn se_recompare(self) -> bool {
        match self {
            SorteDeNonComparaison::PiecesInsuffisantes => false,
            SorteDeNonComparaison::RienDeLivre
            | SorteDeNonComparaison::SpectacleNonReconnu
            | SorteDeNonComparaison::EffectifAbsent
            | SorteDeNonComparaison::TauxAtmpAbsent
            | SorteDeNonComparaison::CaseDeLaCompagnie
            | SorteDeNonComparaison::SaisieRefusee
            | SorteDeNonComparaison::Panne => true,
        }
    }

    /// VA-T-ELLE A L'EDITEUR ? Les tickets sont pour l'editeur, les avertissements pour la compagnie (Leandre,
    /// 01/12/2026 : « une paie importée qu'une compagnie n'a pas rempli la case, elle ne doit pas aller au filet, sauf si
    /// la compagnie ne peut pas remplir la case »). Ce qu'une case de la compagnie donnera (l'effectif, le taux AT/MP, une
    /// case d'une fiche, la fiche d'un spectacle) se demande a la compagnie et ne part pas : la paie se compare quand elle
    /// est remplie (`se_recompare`). Des pieces qui ne suffisent pas ne partent pas non plus : chaque ligne du bulletin
    /// s'est lue seule, et celle qu'on ne connait pas est partie (`lignes_imprimees`). Ce que seul le logiciel peut changer
    /// (ce qu'il livre, une saisie que son calcul refuse, une panne) part.
    pub fn dite_a_l_editeur(self) -> bool {
        match self {
            SorteDeNonComparaison::EffectifAbsent
            | SorteDeNonComparaison::TauxAtmpAbsent
            | SorteDeNonComparaison::CaseDeLaCompagnie
            | SorteDeNonComparaison::SpectacleNonReconnu
            | SorteDeNonComparaison::PiecesInsuffisantes => false,
            SorteDeNonComparaison::RienDeLivre | SorteDeNonComparaison::SaisieRefusee | SorteDeNonComparaison::Panne => true,
        }
    }

    /// Son code, tel que le genre de l'incident l'ecrit.
    pub fn code(self) -> &'static str {
        match self {
            SorteDeNonComparaison::RienDeLivre => "rien_de_livre",
            SorteDeNonComparaison::SpectacleNonReconnu => "spectacle_non_reconnu",
            SorteDeNonComparaison::EffectifAbsent => "effectif_absent",
            SorteDeNonComparaison::TauxAtmpAbsent => "taux_atmp_absent",
            SorteDeNonComparaison::CaseDeLaCompagnie => "case_de_la_compagnie",
            SorteDeNonComparaison::SaisieRefusee => "saisie_refusee",
            SorteDeNonComparaison::PiecesInsuffisantes => "pieces_insuffisantes",
            SorteDeNonComparaison::Panne => "panne",
        }
    }

    /// LA SORTE D'UN REFUS DU CALCUL de la saisie refaite, par sa classe (`a_refaire`) : une case d'une fiche de la
    /// compagnie, ou la saisie que les pieces ont donnee. L'effectif et le taux AT/MP, que leur classe nomme aussi, se
    /// rangent a part (`du_refus`).
    fn du_calcul(raison: &Echec) -> SorteDeNonComparaison {
        use socle::echec::Classe;
        match raison.classe {
            Some(Classe::Manque | Classe::CaseExigee | Classe::FicheRefusee | Classe::ValeurARedire) => SorteDeNonComparaison::CaseDeLaCompagnie,
            _ => SorteDeNonComparaison::SaisieRefusee,
        }
    }

    /// LA SORTE DU REFUS `raison` d'une saisie refaite, venu de l'endroit `vient` (`Suivi::sorte`, `None` : un refus des
    /// pieces). Le logiciel qui ne livre rien d'abord ; une case d'une fiche que la compagnie ressaisit (une fiche que sa
    /// verification refuse, une valeur illisible a redire : AGENTS, « Vide et illisible ») est de son cote, comme un
    /// manque ; puis une panne ; un manque, sa sorte : celle de sa classe quand elle nomme l'effectif ou le taux AT/MP,
    /// sinon celle de l'endroit qui l'a note.
    fn du_refus(raison: &Echec, rien_de_livre: bool, vient: Option<SorteDeNonComparaison>) -> SorteDeNonComparaison {
        if rien_de_livre {
            return SorteDeNonComparaison::RienDeLivre;
        }
        if matches!(raison.classe, Some(socle::echec::Classe::FicheRefusee | socle::echec::Classe::ValeurARedire)) {
            return SorteDeNonComparaison::CaseDeLaCompagnie;
        }
        if !raison.dit_un_manque() {
            return SorteDeNonComparaison::Panne;
        }
        match (raison.classe, vient) {
            (Some(socle::echec::Classe::EffectifAbsent), _) => SorteDeNonComparaison::EffectifAbsent,
            (Some(socle::echec::Classe::TauxAtmpAbsent), _) => SorteDeNonComparaison::TauxAtmpAbsent,
            (_, Some(s)) => s,
            (_, None) => SorteDeNonComparaison::PiecesInsuffisantes,
        }
    }
}

impl std::fmt::Display for SorteDeNonComparaison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl serde::Serialize for SorteDeNonComparaison {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

/// Quand le bulletin importe n'imprime pas la premiere a part, elle se compare dans la seconde (le modele de l'arrete
/// du 25/02/2016, art. 3 : « Autres charges dues par l'employeur » ; la ligne « Retraite complementaire, CEG et CET »).
/// Thalie Sante n'a pas d'entree dans la table de lecture des bulletins (`bulletins-lecture-base.json`) : aucun bulletin
/// importe ne l'imprime a part, et les notres (ses deux tranches) se comparent dans « Autres ».
const REPLIS: [(IdDeCotisation, RegroupementDeComparaison); 4] = [
    (CONGES_SPEC, RegroupementDeComparaison::Autres),
    (THALIE, RegroupementDeComparaison::Autres),
    (THALIE_TB, RegroupementDeComparaison::Autres),
    (CET, RegroupementDeComparaison::Cotisation(RETRAITE_T1)),
];

/// La cotisation d'une ligne de la paie calculee, au grain ou un bulletin l'imprime : les contributions que
/// l'employeur paie seul et que le modele agrege (`autres`), les cotisations de la convention (`convention`), les
/// tranches de l'Apec et les garanties de prevoyance de la paie (`garanties`, `calcul::garanties_de_prevoyance`) ; les
/// autres gardent leur identifiant du bareme.
pub fn cotisation_de(l: &LigneCotisation, garanties: &[IdDeCotisation]) -> RegroupementDeComparaison {
    let seule_employeur = l.taux_sal.is_none() && l.montant_sal.est_nul();
    if garanties.contains(&l.id) {
        return RegroupementDeComparaison::Cotisation(PREVOYANCE);
    }
    if RegroupementDeComparaison::DE_L_APEC.contains(&l.id) {
        return RegroupementDeComparaison::Apec;
    }
    if seule_employeur && RegroupementDeComparaison::DE_L_EMPLOYEUR_SEUL.contains(&l.id) {
        return RegroupementDeComparaison::Autres;
    }
    if RegroupementDeComparaison::DE_LA_CONVENTION.contains(&l.id) {
        return RegroupementDeComparaison::Convention;
    }
    RegroupementDeComparaison::Cotisation(l.id.clone())
}

/// Un centime : l'ecart de montant qu'un arrondi fait sur une ligne, et qui n'est pas un ecart.
const UN_CENTIME: Montant = Montant::UN_CENTIME;

/// Cinq dix-milliemes de point : l'ecart de taux qui n'en est pas un.
pub(crate) const ECART_DE_TAUX_TOLERE: Taux = Taux::CINQ_DIX_MILLIEMES;

/// Le taux AT/MP notifie d'un pour cent auquel la paie importee se calcule d'abord : sa ligne AT/MP y porte le facteur
/// que le bareme applique au contrat, d'ou se lit le taux notifie que le bulletin a applique.
const TAUX_ATMP_D_ESSAI: Taux = Taux::points(1);

/// LA PREMIERE ANNEE DONT CHAQUE PAIE IMPORTEE SE COMPARE TOUJOURS : une decision de l'editeur, pas un texte (Leandre,
/// 23/11/2026 : « Si ça arrive avant 2026, on compare pas d'après moi. » « On aura toujours les barèmes pour comparer. »
/// « On n'a pas les barèmes de toutes les conventions »). Avant, une paie dont le logiciel ne livre pas de quoi la
/// calculer (`RienDeLivre`) entre dans l'historique sans comparaison ni incident ; a partir d'elle, ce manque fait un
/// incident.
pub const COMPAREE_TOUJOURS_DES: socle::mois::Annee = socle::annee!("2026");

/// Les comparaisons de chaque paie de l'engagement importe `imp`, mois par mois. `deja` : la paie de cette empreinte (`empreinte`) est
/// deja comparee, elle ne se compare pas deux fois. UNE PAIE QUE LA SEULE DSN DECLARE n'a pas de lignes de cotisation a
/// comparer (`PaieVersee::cotisations`, vide sans bulletin) : elle n'est pas une comparaison, ni faite ni manquee, et ne
/// fait aucun incident ; le bulletin du meme mois, repris ensuite, la rend comparable. UNE PAIE D'AVANT
/// `COMPAREE_TOUJOURS_DES` DONT LE LOGICIEL NE LIVRE PAS DE QUOI LA CALCULER (le bareme de son annee, la couche de sa
/// convention : `droit::contexte::RienDeLivre`) non plus : elle n'entre pas au registre, et la version qui livrera ce qui
/// manque la comparera a l'ouverture. Chaque paie se calcule sur `lu`, le jour qu'on est `aujourdhui`, datee de la fin
/// de son mois.
pub fn comparer(lu: &Arc<LuDeLaCompagnie>, aujourdhui: Jour, compagnie: &VariablesDeLaCompagnie, imp: &Importe, deja: &dyn Fn(&EmpreinteCourte) -> bool) -> Vec<Comparaison> {
    saisies_refaites(imp)
        .into_iter()
        .filter(|(_, p, ..)| p.cotisations.is_some())
        .filter_map(|(mois, p, nature, jours_comptes)| {
            let empreinte = empreinte(imp, mois, p);
            if deja(&empreinte) {
                return None;
            }
            let logiciel = p.bulletin.as_ref().and_then(|b| b.logiciel.clone());
            let mut suivi = Suivi::default();
            let mut ecarts = jours_comptes.clone().and_then(|j| refaire(lu, aujourdhui, compagnie, imp, mois, p, nature, j, &[], None, &mut suivi)).and_then(|r| confronter(&r, p, mois, &mut suivi));
            // UNE PAIE QUI RETOMBE EXACTEMENT SUR DES ECARTS CONNUS se refait, en memoire, aux taux que l'ancien logiciel a
            // appliques a ces lignes-la (`Contexte::avec_les_taux_appliques`), et se compare tout de nouveau : ce qui en
            // retombe (la prevoyance patronale dans l'assiette de la CSG, les nets) ne sonne pas, ce qui s'ecarte encore
            // sonne. Les ecarts connus de taux sont ceux de la premiere comparaison, au taux du texte.
            if ecarts.is_ok() && !suivi.appliques.is_empty() {
                let appliques = std::mem::take(&mut suivi.appliques);
                let mut refait = Suivi::default();
                ecarts = jours_comptes.clone().and_then(|j| refaire(lu, aujourdhui, compagnie, imp, mois, p, nature, j, &appliques, None, &mut refait)).and_then(|r| confronter(&r, p, mois, &mut refait));
                let mut connus = std::mem::take(&mut suivi.connus);
                for k in refait.connus.drain(..) {
                    if !connus.contains(&k) {
                        connus.push(k);
                    }
                }
                suivi = Suivi { connus, ..refait };
            }
            let Suivi { statut, cadre, taux_atmp, rien_de_livre, sorte, connus, appliques: _ } = suivi;
            // LES LIGNES, UNE A UNE, D'ABORD ; puis ce que toute la paie ajoute, quand elle se refait. Les ecarts connus sont
            // ceux de la paie refaite, sinon ceux de ses lignes.
            let emploi = p.emploi_des_pieces();
            let situation = Situation {
                logiciel: logiciel.as_ref(),
                mois,
                statut: statut.or(emploi.and_then(|e| e.statut)),
                au_mois: nature.proprietes().ok().map(|n| n.mensuelle()),
                remunerations: p.lignes.iter().filter(|l| l.soumis).count(),
            };
            let cotisations = p.cotisations.as_deref()?;
            let lignes = taux_de_la_periode(lu, aujourdhui, mois).and_then(|t| lignes_imprimees::lire(cotisations, situation, t.as_ref()));
            let (lignes, ecarts) = match lignes {
                Ok(l) => (l, ecarts),
                Err(e) => (LignesLues::default(), Err(e)),
            };
            let mut non_rattachees = lignes.non_rattachees;
            for l in p.lignes.iter().filter(|l| l.soumis && l.rubrique.is_none()) {
                if !non_rattachees.contains(&l.libelle) {
                    non_rattachees.push(l.libelle.clone());
                }
            }
            let (ecarts, connus, pas_refaite) = match ecarts {
                Ok(paie) => (une_fois(paie.into_iter().chain(lignes.ecarts).collect()), connus, None),
                Err(raison) => (une_fois(lignes.ecarts), lignes.connus, Some(NonComparee { sorte: SorteDeNonComparaison::du_refus(&raison, rien_de_livre, sorte), raison })),
            };
            Some(Comparaison { empreinte, mois, logiciel, nature: Some(nature), statut, cadre, taux_atmp, ecarts, pas_refaite, non_rattachees, connus })
        })
        .collect()
}

/// LA PAIE QUE CE MOTEUR CALCULE de la paie importee du mois `mois` de l'engagement importe `imp` : la saisie que la
/// comparaison refait (`comparer`), calculee par le meme chemin, avec les rappels de salaire `rappels` qui corrigent ce
/// mois quand on en donne (`saisie::Carte::rappels_recus`, `etats::paie_rappelee`). Un refus dit pourquoi elle ne se
/// calcule pas.
pub fn calculee(lu: &Arc<LuDeLaCompagnie>, aujourdhui: Jour, compagnie: &VariablesDeLaCompagnie, imp: &Importe, mois: Mois, rappels: Option<Vec<crate::LignePaie>>) -> R<crate::calcul::Paie> {
    let Some((_, p, nature, jours_comptes)) = saisies_refaites(imp).into_iter().find(|(m, ..)| *m == mois) else {
        return Err(match imp.paies().contains_key(&mois) {
            true => socle::refus!("la nature de son contrat reste à dire : la paie ne se refait pas avant (règle 6)"),
            false => socle::refus!("l'engagement importé n'a pas de paie en {}", mois),
        });
    };
    refaire(lu, aujourdhui, compagnie, imp, mois, p, nature, jours_comptes?, &[], rappels, &mut Suivi::default()).map(|r| r.paie)
}

/// Les paies de l'engagement importe `imp` que ce moteur refait : chacune avec son mois, la nature du contrat et le
/// nombre de jours travailles que les pieces comptent pour le mois (`Importe::activite_du_mois`, la seule regle). UN CONTRAT DONT LA NATURE RESTE A DIRE
/// (sans `nature`, celui d'un permanent : `import::nature`) n'en a aucune : une nature ne se devine pas (regle 6) ; ses
/// paies se refont une fois sa nature dite.
/// Ses jours comptes se lisent avec sa nature (`Importe::activite_du_mois`) : une nature que le moteur ne connait pas
/// refuse sur chaque paie, que sa comparaison dit non faite.
fn saisies_refaites(imp: &Importe) -> Vec<(Mois, &PaieVersee, NatureDeContrat, R<Option<socle::grandeurs::Jours>>)> {
    let paies = imp.paies();
    imp.nature().into_iter().flat_map(|nature| paies.iter().map(move |(&mois, p)| (mois, p, nature, imp.activite_du_mois(mois).map(|a| a.jours)))).collect()
}

/// L'AT/MP QUE LE BULLETIN IMPRIME (son taux employeur, son montant, sa base), quand il en imprime un taux ou un montant
/// non nul : la comparaison le lit pour une annee dont la compagnie n'a pas dit le taux (`refaire`).
fn atmp_du_bulletin(cotisations: &[CotisationImprimee]) -> Option<(Option<Taux>, Option<Montant>, Option<Montant>)> {
    cotisations
        .iter()
        .find(|l| l.cotisation == Some(RegroupementDeComparaison::Cotisation(ATMP)))
        .map(|l| (l.taux_employeur, l.montant_employeur, l.base.and_then(crate::calcul::BaseDeCotisation::montant)))
        .filter(|(t, m, _)| t.is_some() || m.is_some_and(|m| !m.est_nul()))
}

/// LES ANNEES D'AVANT `an` DONT LE TAUX AT/MP MANQUE A UNE PAIE IMPORTEE QUI SE COMPARE (« Pour démarrer » les demande,
/// `declarations::demarrage`) : l'annee d'une paie a comparer (`saisies_refaites`, ses cotisations imprimees) dont le
/// bulletin n'imprime pas l'AT/MP (`atmp_du_bulletin` : la comparaison le lirait), que le logiciel sait calculer (le
/// bareme de son annee est livre) et dont la fiche Employeur ne donne pas le taux (`Contexte::taux_atmp_de` : aucun
/// code, ou le taux de l'annee qui manque, ou une ligne de taux illisible, a ressaisir). L'annee du jour a sa propre ligne.
///
/// Une liste qui se regarde ne se ferme pas sur ce qui ne se lit pas : un engagement importe qui ne se lit pas, ou
/// l'annee dont le logiciel ne lit pas le bareme, ne se compare pas (la comparaison le dit a l'editeur) et ne demande
/// rien ici ; seul le disque qui refuse remonte. Les engagements ne se lisent que si un fichier d'engagements est d'une
/// annee d'avant (son mois est le premier de ses engagements, `stock::Objet::fichier`) : sinon aucune paie n'y est.
pub fn annees_du_taux_atmp_a_dire(ctx: &Contexte, an: socle::mois::Annee) -> R<std::collections::BTreeSet<socle::mois::Annee>> {
    let mut annees = std::collections::BTreeSet::new();
    let debut = an.janvier();
    if !crate::stock::fichiers(&ctx.racine)?.iter().any(|m| *m < debut) {
        return Ok(annees);
    }
    let Some(stock) = de_cote(crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues))? else { return Ok(annees) };
    let Some(objets) = de_cote(stock.objets())? else { return Ok(annees) };
    // Chaque annee se juge une fois, a sa premiere paie qui demanderait le taux.
    let mut jugees = std::collections::BTreeSet::new();
    for o in objets.into_iter().filter(|o| o.fichier < debut) {
        let Some(imp) = crate::importe::Importe::de(o) else { continue };
        for (mois, p, ..) in saisies_refaites(&imp) {
            let y = mois.annee();
            if y >= an || jugees.contains(&y) || p.cotisations.as_deref().is_none_or(|c| atmp_du_bulletin(c).is_some()) {
                continue;
            }
            jugees.insert(y);
            let Some(Ok(())) = de_cote(ctx.de_quoi_calculer(&y.dernier_jour()))? else { continue };
            let dit = match ctx.taux_atmp_de(y) {
                Some(t) => de_cote(t)?.is_some(),
                None => false,
            };
            if !dit {
                annees.insert(y);
            }
        }
    }
    Ok(annees)
}

/// Ce que la saisie refaite dit de la paie, et ce que la comparaison note en chemin (`Comparaison`).
#[derive(Default)]
struct Suivi {
    statut: Option<droit::fiche::Statut>,
    cadre: Option<bool>,
    taux_atmp: Option<OrigineDuTauxAtmp>,
    /// Le logiciel ne livre pas de quoi la calculer (`droit::contexte::RienDeLivre`).
    rien_de_livre: bool,
    /// La sorte de raison que l'endroit d'un refus dit (`a_refaire`, `refusee`, `non_reconnu`) ; aucune : un refus que
    /// les pieces font (`SorteDeNonComparaison::du_refus`).
    sorte: Option<SorteDeNonComparaison>,
    connus: Vec<crate::ecarts_connus::EcartConnuConstate>,
    /// Les taux que l'ancien logiciel a appliques aux lignes des ecarts connus constates (`confronter`), auxquels la
    /// paie se refait (`comparer`).
    appliques: Vec<droit::contexte::TauxApplique>,
}

/// LA PREUVE QU'UNE SAISIE SE LIT POUR LA COMPARAISON D'UNE PAIE IMPORTEE (`crate::LectureDesCartes::Comparaison`) : seule
/// `refaire` la fabrique (son champ est prive a ce module). Elle seule laisse un CDDU se calculer sans spectacle
/// (`carte::CarteLue::CdduSansSpectacle`) ; aucune validation, aucun ecran ni aucune declaration ne l'a.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PourLaComparaison(());

/// La paie refaite (`refaire`), et ce que la comparaison en lit.
struct Refaite<'a> {
    paie: crate::calcul::Paie,
    garanties: Vec<IdDeCotisation>,
    /// Le taux AT/MP du calcul est celui que le bulletin applique : l'AT/MP ne se compare pas.
    atmp_lu: bool,
    /// Les lignes de cotisation que le bulletin imprime.
    cotisations: &'a [CotisationImprimee],
}

/// LA SAISIE REFAITE de la paie importee `p` (l'en-tete du module), calculee comme la validation la calculerait ; `c`
/// note ce qu'elle lit du statut, de la qualite de cadre et du taux AT/MP, et si un refus du calcul la fera refaire. Elle
/// se calcule sur `lu`, datee de la fin du mois.
fn refaire<'a>(
    lu: &Arc<LuDeLaCompagnie>,
    aujourdhui: Jour,
    compagnie: &VariablesDeLaCompagnie,
    imp: &Importe,
    mois: Mois,
    p: &'a PaieVersee,
    nature: NatureDeContrat,
    jours_comptes: Option<socle::grandeurs::Jours>,
    appliques: &[droit::contexte::TauxApplique],
    rappels: Option<Vec<crate::LignePaie>>,
    c: &mut Suivi,
) -> R<Refaite<'a>> {
    let fin = mois.dernier_jour();
    let annee = mois.annee();
    let mut ctx = Contexte::de(lu.clone(), aujourdhui, fin).avec_les_taux_appliques(appliques.to_vec());
    // CE QUE LE LOGICIEL NE LIVRE PAS (le bareme de l'annee, la couche de la convention), avant toute autre raison : une
    // version suivante peut l'apporter, la paie se compare de nouveau a l'ouverture suivante (sa sorte, `RienDeLivre`),
    // et `comparer` dit si elle compte.
    if let Err(rien) = ctx.de_quoi_calculer(&fin).map_err(|m| a_refaire(c, m))? {
        c.rien_de_livre = true;
        return Err(rien.into());
    }
    let jours_comptes = match jours_comptes.map(socle::grandeurs::entiere) {
        None => None,
        Some(Some(n)) => Some(n),
        Some(None) => return Err(socle::refus!("le bulletin compte des jours travaillés qui ne sont pas un nombre entier")),
    };
    // La convention fait la couche du bareme (regle 8) : sans elle, le calcul n'est pas celui de la compagnie.
    if !ctx.entreprise.idcc.est_dite() {
        return Err(a_refaire(c, socle::refus!("la convention collective de l'employeur n'est pas renseignée : le calcul n'aurait pas sa couche").reclasser(socle::echec::Classe::Manque)));
    }
    let brut = imp.objet().carte();
    let salarie = brut.salarie.as_ref().ok_or_else(|| socle::refus!("l'engagement importé ne nomme pas son salarié"))?;
    // Une paie importee dont la fiche du salarie manque est un defaut de l'import (il ecrit la fiche avec la paie), que la
    // compagnie ne peut pas reparer : elle va a l'editeur, pas dans ce qu'on demande a la compagnie.
    let fiche = ctx.fiche_de(salarie).map_err(|m| refusee(c, m))?;
    // L'ABATTEMENT QUE LE BULLETIN IMPRIME (`PaieVersee::abattement`) : la deduction forfaitaire specifique est un choix de
    // la compagnie, salarie par salarie, que la fiche porte par sa profession (arrete du 4 septembre 2025, art. 9, I).
    // Tant que la fiche ne la dit pas, la paie refaite sans elle ne serait pas celle du bulletin : elle se compare quand
    // la fiche la dit.
    // Ce qui manque se nomme tel qu'il manque : l'option de l'entreprise d'abord, sans laquelle la profession ne s'ouvre
    // pas (`si_entreprise` de `champs-base.json`), puis la profession du salarie.
    if let Some(t) = p.abattement.filter(|t| *t > Taux::ZERO) {
        let option = ctx.entreprise.deduction_forfaitaire_option.dite().copied();
        let manque = if option.is_none() {
            Some("la fiche Employeur ne dit pas si la compagnie l'applique : la paie se compare quand elle le dit")
        } else if option == Some(droit::fiche::OptionDfs::NonAppliquee) {
            // Refaite sans lui, elle differerait toujours : la compagnie dit d'aujourd'hui, le bulletin d'hier.
            Some("la fiche Employeur dit que la compagnie ne l'applique pas : cette paie ne se compare pas")
        } else if !fiche.deduction_forfaitaire.est_dite() {
            Some(concat!("la fiche du salarié (", droit::page!(Salaries), ") ne dit pas sa profession : la paie se compare quand elle la dit"))
        } else {
            None
        };
        if let Some(manque) = manque {
            return Err(a_refaire(
                c,
                socle::refus!("le bulletin imprime un abattement de {} % (la déduction forfaitaire spécifique) et {}", socle::texte::virgule(t), manque)
                    .reclasser(socle::echec::Classe::Manque),
            ));
        }
    }
    // L'EMPLOI DE CETTE PAIE, son statut et sa qualite de cadre compris, est celui que ses pieces disent
    // (`PaieVersee::emploi_des_pieces`) : le metier appartient a l'engagement, pas au salarie (`atelier/AGENTS.md`), et un salarie
    // artiste sur un contrat, non cadre au regime general sur un autre, se calcule chaque fois sous le sien. La fiche
    // du salarie ne les dit pas a sa place.
    let emploi = p.emploi_des_pieces();
    c.statut = emploi.as_ref().and_then(|e| e.statut);
    c.cadre = emploi.as_ref().and_then(|e| e.statut_categoriel_rc).map(|s| s == droit::fiche::StatutCategorielRc::Cadre);
    let Some(cotisations) = &p.cotisations else {
        return Err(socle::refus!("la paie importée n'a pas de bulletin : la DSN seule ne porte pas ses lignes de cotisation"));
    };
    // Ce qu'aucune piece de la paie ne dit, la paie ne se refait pas sans lui ; elle se compare quand une piece neuve le
    // dit (`taits_des_pieces`).
    let taits: Vec<&str> = [(c.statut.is_none(), "si le salarié est artiste ou technicien"), (c.cadre.is_none(), "s'il est cadre ou non cadre")]
        .into_iter()
        .filter_map(|(manque, quoi)| manque.then_some(quoi))
        .collect();
    if !taits.is_empty() {
        return Err(taits_des_pieces(
            c,
            socle::refus!("ni le bulletin ni la DSN de ce contrat ne disent {} : la paie se compare quand une pièce le dit", taits.join(", ni ")),
        ));
    }
    // LE TAUX AT/MP est celui de l'etablissement, notifie par l'Assurance Maladie. Une compagnie qui n'a pas encore pose
    // le sien pour l'annee lit celui que le bulletin applique (son taux employeur, sinon son montant sur sa base ; un
    // bulletin qui n'imprime que le montant, sur l'assiette de la ligne AT/MP calculee ici), ramene au taux notifie par
    // le facteur que le bareme applique a ce contrat (`droit::bareme::bareme_atmp`), au centieme de point comme un taux
    // notifie. L'AT/MP n'est alors pas compare : il est l'entree.
    let an = annee;
    let mut atmp_imprime: Option<(Option<Taux>, Option<Montant>, Option<Montant>)> = None;
    if !ctx.taux_atmp_dit(an) {
        atmp_imprime = atmp_du_bulletin(cotisations);
        if atmp_imprime.is_some() {
            ctx = ctx.avec_le_taux_atmp_lu(an, TAUX_ATMP_D_ESSAI);
        } else if let Some(attendu) = ctx.taux_atmp_attendu(an) {
            // Le bulletin d'un autre logiciel a applique le taux de son annee : celui d'avant ne le juge pas.
            return Err(attendu);
        }
    }
    let atmp_lu = atmp_imprime.is_some();
    c.taux_atmp = Some(if atmp_lu { OrigineDuTauxAtmp::Bulletin } else { OrigineDuTauxAtmp::Compagnie });
    // Les jours travailles que le bulletin dit, chacun sur chaque ligne (les jours de l'engagement en sont la reunion).
    let mut jours: Vec<crate::DateDeLigne> = p.dates.iter().flat_map(|d| d.jours()).map(crate::DateDeLigne::Nue).collect();
    // UN BULLETIN QUI N'IMPRIME PAS SES JOURS TRAVAILLES en dit la periode et le nombre (`jours_comptes`) :
    // - autant de jours que la periode : ce sont tous les siens ;
    // - moins, dans une periode qui tient dans un mois : le calcul ne lit des jours que leur nombre, leur mois et le
    //   premier. Le plafond d'un artiste engage moins de cinq jours compte 12 heures du plafond horaire de l'annee par
    //   journee (arrete du 24/01/1975, art. 3, al. 2 : `droit::plafond`), et l'engagement court se juge sur le debut et
    //   la fin du contrat ; le minimum conventionnel et le bareme se
    //   lisent au premier jour, qui est le debut de la periode. Le debut et les jours qui le suivent en tiennent lieu.
    // Sans ce nombre, une periode de plus d'un jour ne dit pas combien : la paie ne se compare pas.
    let mensuelle = nature.proprietes().map_err(|m| refusee(c, m))?.mensuelle();
    if jours.is_empty() && !mensuelle {
        if let Some(contrat) = p.periode.and_then(|o| o.fermee()) {
            // Les jours de la periode, du premier au dernier.
            let de_la_periode: Vec<socle::date::Jour> = contrat.jours().collect();
            let periode = socle::grandeurs::Jours::de_dates(de_la_periode.len());
            let un = socle::grandeurs::Jours::UN;
            let un_mois = contrat.mois().len() == 1;
            let n = if periode == un { Some(un) } else { jours_comptes.filter(|n| *n >= un && *n <= periode && (*n == periode || un_mois)) };
            let Some(n) = n else {
                return Err(refus(match jours_comptes {
                    None => "le bulletin imprime sa période sans ses jours travaillés ni leur nombre",
                    Some(n) if n > periode => "le bulletin compte plus de jours travaillés que sa période n'en a",
                    Some(_) => "le bulletin ne dit pas lesquels de ses jours travaillés tombent dans chacun des mois de sa période",
                }));
            };
            // Ses `n` premiers jours en tiennent lieu.
            for (k, j) in de_la_periode.into_iter().enumerate() {
                if socle::grandeurs::Jours::de_dates(k + 1) > n {
                    break;
                }
                jours.push(crate::DateDeLigne::Nue(j));
            }
        }
    }
    // La ligne de salaire d'un contrat paye au mois (`contrat_au_mois` en lit son salaire mensuel et ses heures par mois).
    let mut au_mois: Option<&crate::importe::LigneImprimee> = None;
    let mut saisies = Vec::new();
    for l in &p.lignes {
        let libelle = &l.libelle;
        let Some(r) = &l.rubrique else {
            if !l.soumis {
                continue;
            }
            return Err(socle::refus!("la ligne de rémunération « {} » ne se rattache à aucune rubrique du catalogue", libelle));
        };
        use crate::ligne::{self, Cle, FormeSaisie, LigneDonnee, LignePaie, PaiementDeLigne, TauxDeLigne};
        let lue = ctx.lu.catalogues().and_then(|cat| cat.rubrique(r, &fin)).map_err(|m| refusee(c, m))?;
        // UN CONTRAT PAYE AU MOIS : la comparaison n'en lit que sa ligne de salaire et ses frais (`crate::se_saisit_au_mois`) ;
        // son salaire se dit dans les cases de sa carte (`conges::lignes_du_mois` le compose), lues sur sa ligne de salaire.
        // Un avantage en nature ne se refait pas : le bulletin n'imprime pas son genre, que sa ligne doit dire
        // (`droit::catalogue::code_54`).
        if mensuelle && !crate::se_saisit_au_mois(&lue.regle()) {
            if lue.regle() != droit::catalogue::HEURE && lue.regle() != crate::conges::MOIS_PAYE {
                return Err(socle::refus!(
                    "le bulletin d'un contrat payé au mois imprime « {} » : la comparaison n'en lit que la ligne de son salaire mensuel et ses frais (repas, nuitées, restauration, double résidence, installation, journée à l'étranger, abonnement de transport, forfait mobilités durables)",
                    libelle
                ));
            }
            if au_mois.is_some() {
                return Err(socle::refus!("le bulletin d'un contrat payé au mois imprime une seconde ligne de salaire (« {} ») : son salaire mensuel ne s'y lit pas", libelle));
            }
            au_mois = Some(l);
            continue;
        }
        let paiement = l.paiement.ok_or_else(|| socle::refus!("la ligne « {} » n'imprime pas sa quantité et son taux", libelle))?;
        // Une ligne d'une rubrique que le moteur pose (des heures en plus) : telle que le moteur la compose.
        let Some(forme) = FormeSaisie::de(&lue).map_err(|m| refusee(c, m))? else {
            saisies.push(LignePaie::Composee(ligne::Composee { rubrique: lue.code, paiement, heures: l.heures_par_unite(), precision: None, libelle: None, dates: jours.clone() }));
            continue;
        };
        // LA LIGNE DANS LA FORME QUE LE CATALOGUE DEMANDE DE SA RUBRIQUE, rangee par la porte d'une ligne saisie
        // (`LigneDonnee::ranger`) : elle dit les cles de cette forme, de ce que la ligne imprimee paie. Sa quantite est dans
        // l'unite de sa rubrique, comme l'import l'a rattachee ; son taux, un montant unitaire (une rubrique qui n'est pas
        // en pourcentage) ; une ligne en pourcentage, sa base et la part qu'elle en paie, en pourcent ; une ligne au
        // montant, sa quantite fois son taux, comme le bulletin l'imprime.
        let voulue = |c: Cle| forme.cles().contains(&c);
        let par_unite = || match paiement.taux() {
            TauxDeLigne::ParUnite(u) => Ok(u),
            TauxDeLigne::PartDeLaBase(_) => Err(socle::refus!(socle::du_logiciel!("La ligne « {} » paie une part de sa base, et sa rubrique ne la saisit pas ainsi."), libelle)),
            TauxDeLigne::Majore(..) => Err(socle::refus!(socle::du_logiciel!("La ligne « {} » paie des heures majorées, que l'import ne lit pas."), libelle)),
        };
        let (base, part) = match (voulue(Cle::Base), paiement) {
            (false, PaiementDeLigne::HeuresMajorees(_, _, part)) if voulue(Cle::TauxMajoration) => (None, Some(Some(part.en_taux()))),
            (false, _) => (None, None),
            (true, PaiementDeLigne::Base(base, part)) => (Some(Some(base)), Some(Some(part.en_taux()))),
            (true, _) => return Err(socle::refus!(socle::du_logiciel!("La ligne « {} » est d'une rubrique en pourcentage, et l'import ne lui a pas donné de base."), libelle)),
        };
        let donnee = LigneDonnee {
            rubrique: Some(lue.code.clone()),
            quantite: voulue(Cle::Quantite).then_some(paiement.quantite()),
            taux: if voulue(Cle::Taux) { Some(Some(par_unite()?)) } else { None },
            // La saisie ne porte que des heures par unite : le total que la ligne imprime s'y partage, ici seulement.
            heures: voulue(Cle::Heures).then(|| l.heures_par_unite()),
            base,
            taux_majoration: part,
            montant: voulue(Cle::Montant).then_some(Some(paiement.montant())),
            dates: voulue(Cle::Dates).then(|| jours.clone()),
            ..LigneDonnee::default()
        };
        saisies.push(donnee.ranger(&lue).map_err(|m| refusee(c, m))?);
    }
    // LE SPECTACLE DE LA PAIE, par la seule regle (`importe::spectacle_de_la_paie`) ; quand aucune fiche ne le porte
    // encore, la paie se compare de nouveau quand elle existe (`introuvable`). Une paie dont les pieces ne designent aucun
    // spectacle se refait sans lui (`carte::CarteLue::CdduSansSpectacle`) : le calcul n'en lit alors que la convention
    // de la compagnie (`minima::idcc_du_contrat`). Sauf dans une compagnie de la 2642 ou de la 3241, ou le spectacle dit
    // si l'artiste passe a la 1734 (une emission de television) : sans lui, la paie ne se refait pas.
    let spectacle = match mensuelle {
        true => None,
        false => imp.spectacle_de(&ctx, p).map_err(|m| non_reconnu(c, m))?,
    };
    let idcc = ctx.entreprise.idcc.dite();
    if !mensuelle && spectacle.is_none() && (idcc == Some(&droit::fiche::IDCC_2642) || idcc == Some(&droit::fiche::IDCC_3241)) {
        return Err(a_refaire(c, socle::refus!("les pièces ne disent pas le spectacle de ce contrat, et dans cette convention il dit si l'artiste relève de la convention des émissions de télévision : sa paie ne se refait pas")));
    }
    // LE CONTRAT : celui d'un contrat d'usage, la periode de la paie ; celui d'un contrat paye au mois, ses dates
    // (`Importe::contrat_de_la_paie` : sa fin, dite ou declaree, n'est jamais celle du mois que paie un bulletin), son
    // salaire et ses heures (`contrat_au_mois`).
    let (debut, fin_du_contrat, salaire_mensuel, quotite_contrat) = match mensuelle {
        false => (p.periode.map(|o| o.debut()), p.periode.and_then(|o| o.fin()), None, None),
        true => {
            let (contrat, salaire, heures) = contrat_au_mois(imp, p, mois, au_mois)?;
            (Some(contrat.debut()), contrat.fin(), Some(salaire), Some(heures))
        }
    };
    let e = crate::saisie::Carte {
        salarie: Some(salarie.clone()),
        spectacle,
        nature: Some(nature),
        debut,
        fin: fin_du_contrat,
        salaire_mensuel,
        quotite_contrat,
        // Le motif d'un CDD, que l'engagement importe dit ou que sa DSN declare (`Importe::motif_recours`).
        motif_recours: imp.motif_recours().filter(|_| mensuelle),
        // L'emploi que les pieces disent (`PaieVersee::emploi_des_pieces`) ; son libelle lisible, l'engagement le resout de son metier.
        emploi,
        lignes: Some(saisies),
        // Le jour ou l'ancien logiciel a verse : un fait (`Carte::importe`).
        date_paiement: p.verse_le,
        importe: Some(true),
        // L'etablissement de la paie, comme sa paie rangee (`PaieVersee::etablissement_dans`) : son bareme (la zone, la
        // surcharge de l'etablissement) est celui que la paie importee a eu.
        etablissement: p.etablissement_dans(&ctx.entreprise),
        // La carte refaite est celle de l'engagement importe : son calcul lit les mois d'avant de lui seul
        // (`etats::CommeLeurValidation`).
        place: Some(imp.objet().place),
        rappels_recus: rappels,
        ..Default::default()
    };
    // Une case que la nature d'un contrat paye au mois exige, et que ni son bulletin ni l'engagement importe ne disent :
    // la paie ne se refait pas (un CDD, son motif de recours).
    if mensuelle {
        let manquent: Vec<String> = crate::carte::CarteValide::cases_de(nature)
            .iter()
            .filter(|(k, x)| *x == crate::carte::Exige::Obligatoire && !e.dit(*k))
            .map(|(k, _)| format!("« {} »", crate::carte::libelle(*k)))
            .collect();
        if !manquent.is_empty() {
            return Err(socle::refus!(
                "ni le bulletin ni l'engagement importé ne disent {} de ce contrat payé au mois : sa paie ne se refait pas",
                manquent.join(", ")
            ));
        }
    }
    let data = crate::saisie::VueDuMois { mois, taux_cachet: None, engagements: vec![e] };
    let lecture = crate::LectureDesCartes::Comparaison(PourLaComparaison(()));
    let mut saisie = crate::charger_donnees(&ctx, compagnie, &data, lecture, &[]).map_err(|m| a_refaire(c, m))?;
    if let Some((taux, montant, base)) = atmp_imprime {
        // Calcule au taux notifie de 1 %, la ligne AT/MP porte le facteur du contrat, et son assiette.
        let ligne = saisie.paies.first().and_then(|p| p.lignes.iter().find(|l| l.est(&droit::forme_bareme::ATMP)));
        let facteur = ligne.and_then(|l| l.taux_pat).filter(|f| *f > Taux::ZERO);
        let applique = taux.or_else(|| {
            let b = base.or(ligne.and_then(|l| l.base.montant())).filter(|b| !b.est_nul())?;
            Some(montant?.rapport(b)?.en_taux().a_deux_decimales())
        });
        // Au taux d'essai, la ligne calculee porte ce taux par le facteur : le taux notifie est le taux d'essai par le
        // rapport du taux applique au sien.
        if let Some(rapport) = facteur.zip(applique).and_then(|(f, applique)| applique.rapport(f)) {
            let notifie = (TAUX_ATMP_D_ESSAI * rapport).a_deux_decimales();
            ctx = ctx.avec_le_taux_atmp_lu(an, notifie);
            saisie = crate::charger_donnees(&ctx, compagnie, &data, lecture, &[]).map_err(|m| a_refaire(c, m))?;
        }
    }
    let paie = saisie.paies.into_iter().next().ok_or_else(|| refusee(c, socle::refus!("le calcul ne rend aucune paie")))?;
    let garanties = crate::calcul::garanties_de_prevoyance(&ctx, &paie).map_err(|m| refusee(c, m))?;
    Ok(Refaite { paie, garanties, atmp_lu, cotisations })
}

/// LE SALAIRE MENSUEL ET LES HEURES PAR MOIS DU CONTRAT, lus sur la ligne de salaire `l` (de la rubrique `heure` ou
/// `mois`) de la paie importee `p`, d'un mois que le contrat et la paie couvrent entier (`contrat_au_mois`).
///
/// LES HEURES PAR MOIS : la quotite que la DSN deposee declare pour le contrat quand elle la declare (S21.G00.40.013,
/// « la duree contractuelle de travail applicable au salarie », `norme-dsn/texte/bloc-S21.G00.40.txt` l. 595-597 :
/// `PaieVersee::quotite`) ; sinon celles que le bulletin imprime, « le nombre d'heures de travail auxquels se rapporte le
/// salaire » (C. trav. R. 3243-1, 5°, `atelier/reference/sources/code-du-travail/articles-20261028.md` l. 442) : sur
/// une ligne en heures (« Heures », « Heure de travail »), ses heures ; sous une ligne « Salaire mensuel de base »
/// (`rubriques-base.json`, `mois`), qui ne les imprime pas, la duree du travail de l'en-tete (« Durée du travail »,
/// `PaieVersee::duree_du_travail`). Que les heures imprimees soient celles du contrat est une inference, qui ne vaut que
/// d'un mois paye entier, et seulement sans DSN. Que la quotite de la DSN compte des heures PAR MOIS est une INFERENCE
/// aussi : la norme ne fixe pas sa periode (elle en donne l'unite, S21.G00.40.011, et la quotite de reference de
/// l'entreprise, S21.G00.40.012). Un logiciel qui y declare la duree de la semaine fait dire « non comparee » a une paie
/// qui pourrait se comparer ; aucune paie n'en est faussee.
///
/// LE SALAIRE MENSUEL : le montant de la ligne, d'un mois paye entier. Une ligne « Salaire mensuel de base » paie le mois
/// entier quand sa quantite, si elle en imprime une, est un mois. Une ligne en heures paie les heures du mois : quand la
/// DSN declare une autre quotite, le bulletin ne paie pas le mois entier du contrat (une absence, des conges, qui se
/// disent en cases), et son montant n'est pas le salaire mensuel. Ce que le bulletin n'imprime pas ne se devine pas, ni
/// ne se prend dans la table de lecture : le refus dit ce qui manque.
fn salaire_et_heures(l: &crate::importe::LigneImprimee, p: &PaieVersee) -> R<(MontantUnitaire, Heures)> {
    use crate::ligne::PaiementDeLigne;
    let libelle = &l.libelle;
    let montant = l.montant.ok_or_else(|| socle::refus!("le bulletin imprime « {} » sans son montant : le salaire mensuel du contrat ne s'y lit pas", libelle))?;
    let declarees = p.quotite.map(|q| q.heures("la quotité que la DSN déclare pour le contrat (S21.G00.40.013)")).transpose()?;
    let dit = socle::grandeurs::ecrit::sans_zero::dit;
    let heures = match (l.paiement, declarees) {
        (Some(PaiementDeLigne::Heures(imprimees, _)), Some(contrat)) if imprimees != contrat => {
            return Err(socle::refus!(
                "le bulletin imprime « {} » pour {} h, et la DSN déclare un contrat de {} h par mois (S21.G00.40.013) : il ne paie pas le mois entier du contrat, son salaire mensuel ne s'y lit pas",
                libelle,
                dit(imprimees),
                dit(contrat)
            ));
        }
        (Some(PaiementDeLigne::Heures(imprimees, _)), _) => imprimees,
        (Some(PaiementDeLigne::PartDuMois(part, _)), _) if part != Coefficient::UN => {
            return Err(socle::refus!("le bulletin imprime « {} » avec une quantité qui n'est pas un mois entier : le salaire mensuel du contrat ne s'y lit pas", libelle));
        }
        (Some(PaiementDeLigne::PartDuMois(..)) | None, Some(contrat)) => contrat,
        (Some(PaiementDeLigne::PartDuMois(..)) | None, None) => match p.duree_du_travail {
            Some(d) => d,
            None => {
                return Err(socle::refus!(
                    "le bulletin imprime « {} » sans les heures que ce salaire paie, ni sur la ligne ni en en-tête (« Durée du travail »), et aucune DSN ne déclare la durée du contrat",
                    libelle
                )
                .selon(&droit::avis::textes()?.heures_d_un_bulletin))
            }
        },
        (Some(_), _) => return Err(socle::refus!("le bulletin imprime « {} » dans une autre unité que des heures ou le mois : le salaire mensuel du contrat ne s'y lit pas", libelle)),
    };
    Ok((montant.pour_une_unite(), heures))
}

/// Les dates `o` couvrent-elles le mois `mois` entier ? Le mois paye entier se juge ainsi, sur le contrat et sur la
/// paie (`contrat_au_mois`, `effectif_repris`).
pub(crate) fn couvre_le_mois(o: Option<socle::date::PeriodeOuverte>, mois: Mois) -> bool {
    let du_mois = socle::date::Periode::du_mois(mois);
    o.and_then(|o| o.croise(&du_mois)) == Some(du_mois)
}

/// LE CONTRAT PAYE AU MOIS QUE PAIE `p`, le mois `mois` : ses dates (`Importe::contrat_de_la_paie`), et le salaire mensuel
/// et les heures par mois que sa ligne de salaire `ligne` et sa DSN disent (`salaire_et_heures`). Le mois ou le contrat
/// finit, son solde de tout compte se compose de cases (le motif de la rupture, le preavis) qu'aucun bulletin n'imprime :
/// la paie ne se refait pas.
///
/// LE MOIS PAYE ENTIER : le contrat le couvre entier ; et la paie aussi. Une paie qu'un bulletin seul declare a la periode
/// de ce bulletin (`routes::importation::bulletins`) : elle couvre le mois entier. Une paie que la DSN declare a les dates
/// du contrat, que la DSN porte, et non celles du bulletin : le mois qu'elle paie se lit sur sa ligne de salaire, des
/// heures que la DSN declare pour le contrat, ou le mois (`salaire_et_heures`).
fn contrat_au_mois(imp: &Importe, p: &PaieVersee, mois: Mois, ligne: Option<&crate::importe::LigneImprimee>) -> R<(socle::date::PeriodeOuverte, MontantUnitaire, Heures)> {
    let Some(l) = ligne else {
        return Err(socle::refus!("le bulletin d'un contrat payé au mois n'imprime pas la ligne de son salaire mensuel"));
    };
    let Some(contrat) = imp.contrat_de_la_paie(p)? else {
        return Err(socle::refus!("ni l'engagement importé ni le bulletin ne disent le début du contrat"));
    };
    let du_mois = socle::date::Periode::du_mois(mois);
    if contrat.fin().is_some_and(|f| du_mois.contient(&f)) {
        return Err(socle::refus!("le contrat payé au mois finit ce mois-ci : son solde de tout compte se dit en cases (le motif de la rupture, le préavis) qu'un bulletin n'imprime pas"));
    }
    if !couvre_le_mois(Some(contrat), mois) {
        return Err(socle::refus!("le contrat ne couvre qu'une partie du mois : le salaire mensuel du contrat ne s'y lit pas"));
    }
    if p.contrat.d_un_bulletin() && !couvre_le_mois(p.periode, mois) {
        return Err(socle::refus!("le bulletin paie une partie du mois : le salaire mensuel du contrat ne s'y lit pas"));
    }
    let (salaire, heures) = salaire_et_heures(l, p)?;
    Ok((contrat, socle::grandeurs::courte(salaire), socle::grandeurs::courte(heures)))
}

/// Les ecarts de la paie refaite `r` du mois `mois` a ce que le bulletin de la paie importee `p` imprime ; `c` note les
/// ecarts connus de l'ancien logiciel
/// (`ecarts_connus`) qui n'en sont pas. Refus : la table des ecarts connus ne se lit pas.
fn confronter(r: &Refaite, p: &PaieVersee, mois: Mois, c: &mut Suivi) -> R<Vec<Ecart>> {
    let (paie, garanties, atmp_lu, cotisations) = (&r.paie, &r.garanties, r.atmp_lu, r.cotisations);
    let logiciel = p.bulletin.as_ref().and_then(|b| b.logiciel.as_ref());
    // Ce que les cotisations imprimees a tort, deja relevees, font cotiser dans les totaux du bulletin, salarial et
    // employeur.
    let (mut explique_sal, mut explique_pat) = (Montant::ZERO, Montant::ZERO);
    // Les deux cotes, par cotisation.
    let mut leurs: BTreeMap<RegroupementDeComparaison, Vec<&CotisationImprimee>> = BTreeMap::new();
    // Les cotisations que le bulletin imprime apres son total (les facultatives, les exonerations) : hors de ce total.
    let mut hors_total: Vec<RegroupementDeComparaison> = Vec::new();
    for l in cotisations {
        if l.montant_salarie.is_none() && l.montant_employeur.is_none() {
            continue;
        }
        match l.cotisation.clone() {
            Some(code) => {
                if l.hors_total && !hors_total.contains(&code) {
                    hors_total.push(code.clone());
                }
                leurs.entry(code).or_default().push(l)
            }
            // Une ligne que la table ne connait pas : ses lignes lues une a une le disent (`lignes_imprimees`).
            None => {}
        }
    }
    let mut nos: BTreeMap<RegroupementDeComparaison, Vec<&LigneCotisation>> = BTreeMap::new();
    for l in &paie.lignes {
        nos.entry(cotisation_de(l, &garanties)).or_default().push(l);
    }
    for (fin, gros) in REPLIS {
        let fin = RegroupementDeComparaison::Cotisation(fin);
        if !leurs.contains_key(&fin) {
            if let Some(v) = nos.remove(&fin) {
                nos.entry(gros).or_default().extend(v);
            }
        }
    }
    let mut ecarts = Vec::new();
    let mut codes: Vec<&RegroupementDeComparaison> = leurs.keys().chain(nos.keys()).collect();
    codes.sort();
    codes.dedup();
    let somme = |montants: &mut dyn Iterator<Item = Montant>| montants.fold(Montant::ZERO, |a, m| a + m.abs());
    for code in codes {
        if atmp_lu && *code == RegroupementDeComparaison::Cotisation(ATMP) {
            continue;
        }
        let eux: &[&CotisationImprimee] = match leurs.get(code) {
            Some(v) => v,
            None => &[],
        };
        let nous: &[&LigneCotisation] = match nos.get(code) {
            Some(v) => v,
            None => &[],
        };
        let leur_sal = somme(&mut eux.iter().filter_map(|l| l.montant_salarie));
        let leur_pat = somme(&mut eux.iter().filter_map(|l| l.montant_employeur));
        let notre_sal = somme(&mut nous.iter().map(|l| l.montant_sal));
        let notre_pat = somme(&mut nous.iter().map(|l| l.montant_pat));
        let mut libelles: Vec<String> = Vec::new();
        for l in eux.iter().map(|l| l.libelle.clone()).chain(eux.is_empty().then(|| nous.iter().map(|l| l.libelle.clone())).into_iter().flatten()) {
            if !libelles.contains(&l) {
                libelles.push(l);
            }
        }
        let ecart = |mesure| Ecart { cotisation: code.clone(), libelles: libelles.clone(), mesure };
        let (chez_eux, chez_nous) = (leur_sal + leur_pat > Montant::ZERO, notre_sal + notre_pat > Montant::ZERO);
        if chez_nous && !chez_eux {
            ecarts.push(ecart(MesureDeLEcart::AbsenteDuBulletin));
            continue;
        }
        if chez_eux && !chez_nous {
            // UNE COTISATION QUE LE BULLETIN IMPRIME A TORT, DEJA RELEVEE (`Constat::AbsenteDuCalcul`) : ce n'est pas un
            // ecart. Ce qu'elle a fait cotiser de plus ou de moins (son effet, que la ligne connue dit : une deduction
            // compte de moins) est dans le total des cotisations de sa part, s'il l'y compte (`hors_total`).
            let effet = |k: &crate::ecarts_connus::EcartConnu| match k.constate {
                Constat::AbsenteDuCalcul { effet } => Some(effet),
                Constat::Taux { .. } => None,
            };
            match crate::ecarts_connus::de(logiciel, mois, c.statut, code)?.into_iter().find_map(|k| effet(&k).map(|e| (k, e))) {
                Some((k, effet)) => {
                    let employeur = effet.ecart(&mut eux.iter().filter_map(|l| l.montant_employeur));
                    let salarie = effet.ecart(&mut eux.iter().filter_map(|l| l.montant_salarie));
                    if !hors_total.contains(code) {
                        explique_pat = explique_pat + employeur;
                        explique_sal = explique_sal + salarie;
                    }
                    if k.se_dit() {
                        c.connus.push(crate::ecarts_connus::EcartConnuConstate::de(&k, employeur, salarie));
                    }
                }
                None => ecarts.push(ecart(MesureDeLEcart::AbsenteDuCalcul)),
            }
            continue;
        }
        if !chez_eux {
            continue;
        }
        // Un centime par ligne, du cote qui en a le plus.
        let tolerance = UN_CENTIME.fois(eux.len().max(nous.len()));
        // Les ecarts de cette cotisation, avant les ecarts connus.
        let mut ici: Vec<Ecart> = Vec::new();
        let montants: [(fn(Option<Coefficient>) -> MesureDeLEcart, Montant, Montant); 2] =
            [(MesureDeLEcart::MontantSalarie, leur_sal, notre_sal), (MesureDeLEcart::MontantEmployeur, leur_pat, notre_pat)];
        for (mesure, leur, notre) in montants {
            if (leur - notre).abs() > tolerance {
                ici.push(ecart(mesure(relatif(leur, notre))));
            }
        }
        if let ([l], [n]) = (eux, nous) {
            // Une base en heures (la deduction des heures supplementaires) est masquee au bulletin : elle ne se compare pas.
            if let (Some(b), crate::calcul::BaseDeCotisation::Montant(notre)) = (l.base.and_then(crate::calcul::BaseDeCotisation::montant).filter(|_| !n.masquer_base_et_taux), n.base) {
                if (b - notre).abs() > UN_CENTIME {
                    ici.push(ecart(MesureDeLEcart::Base(relatif(b, notre))));
                }
            }
            let taux: [(fn(Taux, Taux) -> MesureDeLEcart, Option<Taux>, Option<Taux>); 2] = [
                (|notre, leur| MesureDeLEcart::TauxSalarie { notre, leur }, l.taux_salarie, n.taux_sal),
                (|notre, leur| MesureDeLEcart::TauxEmployeur { notre, leur }, l.taux_employeur, n.taux_pat),
            ];
            for (mesure, leur, notre) in taux {
                // Un taux se compare quand chaque cote en a un : une ligne calculee sans taux (la reduction generale, un
                // montant fixe) n'en a pas, et ce que le bulletin imprime a sa place n'en est pas un ; le montant compare.
                let (Some(leur), Some(notre)) = (leur, notre) else { continue };
                if (leur - notre).abs() > ECART_DE_TAUX_TOLERE {
                    ici.push(ecart(mesure(notre, leur)));
                }
            }
        }
        // LES ECARTS CONNUS DE L'ANCIEN LOGICIEL (`ecarts_connus`) : une part qui retombe exactement sur une ligne n'est
        // pas un ecart. Son montant est le notre, chaque ligne au taux du texte refaite au taux applique, a la tolerance
        // de la comparaison ; son taux, quand il se compare, est le leur au lieu du notre, exactement.
        for connu in crate::ecarts_connus::de(logiciel, mois, c.statut, code)? {
            let Constat::Taux { grandeur, applique, texte } = connu.constate else { continue };
            let Some(k) = applique.rapport(texte) else { continue };
            let salarie = grandeur == CeQuiDiffere::TauxSalarie;
            let (leur, notre, montant, taux) = match salarie {
                false => (leur_pat, notre_pat, CeQuiDiffere::MontantEmployeur, CeQuiDiffere::TauxEmployeur),
                true => (leur_sal, notre_sal, CeQuiDiffere::MontantSalarie, CeQuiDiffere::TauxSalarie),
            };
            let part = |n: &LigneCotisation| match salarie {
                false => (n.taux_pat, n.montant_pat),
                true => (n.taux_sal, n.montant_sal),
            };
            let au_texte = nous.iter().filter(|n| part(n).0 == Some(texte)).count();
            let attendu = nous.iter().map(|n| part(n)).fold(Montant::ZERO, |a, (t, m)| a + if t == Some(texte) { m.abs() * k } else { m.abs() });
            let taux_au_texte = ici.iter().all(|e| match e.mesure {
                MesureDeLEcart::TauxEmployeur { notre, leur } | MesureDeLEcart::TauxSalarie { notre, leur } if e.mesure.ce_qui_differe() == taux => notre == texte && leur == applique,
                _ => true,
            });
            let montant_ecarte = ici.iter().any(|e| e.mesure.ce_qui_differe() == montant);
            if au_texte == 0 || !taux_au_texte || !montant_ecarte || (leur - attendu).abs() > tolerance {
                continue;
            }
            ici.retain(|e| e.mesure.ce_qui_differe() != montant && e.mesure.ce_qui_differe() != taux);
            // Les lignes au taux du texte, que la paie refaite portera au taux applique (`comparer`).
            let part_du_bareme = if salarie { droit::forme_bareme::Part::TauxSal } else { droit::forme_bareme::Part::TauxPat };
            for n in nous.iter().filter(|n| part(n).0 == Some(texte)) {
                let t = droit::contexte::TauxApplique { cotisation: n.id.clone(), part: part_du_bareme, texte, applique };
                if !c.appliques.contains(&t) {
                    c.appliques.push(t);
                }
            }
            let (employeur, salarie) = if salarie { (Montant::ZERO, leur - notre) } else { (leur - notre, Montant::ZERO) };
            if connu.se_dit() {
                c.connus.push(crate::ecarts_connus::EcartConnuConstate::de(&connu, employeur, salarie));
            }
        }
        ecarts.extend(ici);
    }
    // LES TOTAUX DU BULLETIN, SANS CE QU'IL IMPRIME APRES EUX (`hors_total`) : nos lignes de ces cotisations, rangees
    // comme la comparaison les range (`REPLIS` compris), n'y entrent pas non plus. L'ecart relatif seulement.
    let hors = |f: &dyn Fn(&LigneCotisation) -> Montant| -> Montant {
        nos.iter().filter(|(k, _)| hors_total.contains(k)).flat_map(|(_, v)| v.iter()).fold(Montant::ZERO, |a, l| a + f(l))
    };
    for (cle, notre, leur) in [
        (TotalDuBulletin::CotisationsSalariales, paie.total_sal - hors(&|l| l.montant_sal), p.cotisations_salariales),
        (TotalDuBulletin::CotisationsPatronales, paie.total_pat - hors(&|l| l.montant_pat), p.cotisations_patronales),
        (TotalDuBulletin::NetSocial, paie.net_social, p.net_social),
        (TotalDuBulletin::NetImposable, paie.net_imposable, p.nets.net_imposable),
    ] {
        let Some(leur) = leur else { continue };
        // Un total de cotisations est leur somme : ce qu'une cotisation imprimee a tort, deja relevee, y fait cotiser n'en
        // est pas un ecart.
        let explique = match cle {
            TotalDuBulletin::CotisationsSalariales => explique_sal,
            TotalDuBulletin::CotisationsPatronales => explique_pat,
            TotalDuBulletin::NetSocial | TotalDuBulletin::NetImposable => Montant::ZERO,
        };
        if (leur - (notre + explique)).abs() > UN_CENTIME {
            let r = relatif(leur, notre);
            let mesure = if cle == TotalDuBulletin::CotisationsPatronales { MesureDeLEcart::MontantEmployeur(r) } else { MesureDeLEcart::MontantSalarie(r) };
            ecarts.push(Ecart { cotisation: RegroupementDeComparaison::Total(cle), libelles: Vec::new(), mesure });
        }
    }
    Ok(ecarts)
}

/// LES TAUX QUE LE BAREME CONNAIT AU MOIS `mois` (`droit::taux_connus`) : ceux du socle livre, et ceux que la compagnie
/// ajoute (sa surcouche), quand son bareme se lit. `None` : aucun bareme livre pour ce mois.
fn taux_de_la_periode(lu: &Arc<LuDeLaCompagnie>, aujourdhui: Jour, mois: Mois) -> R<Option<TauxConnus>> {
    let fin = mois.dernier_jour();
    let Some(mut connus) = taux_du_socle(mois)? else { return Ok(None) };
    let ctx = Contexte::de(lu.clone(), aujourdhui, fin);
    if let Some(Some(pile)) = de_cote(ctx.entreprise_lue(&fin).and_then(|e| Ok(de_cote(ctx.bareme_lu(&fin, &e))?)))? {
        connus.ajouter(&pile);
    }
    Ok(Some(connus))
}

/// Ceux du seul socle livre, sans compagnie.
fn taux_du_socle(mois: Mois) -> R<Option<TauxConnus>> {
    Ok(droit::contexte::socle_livre_au(&mois.dernier_jour())?.ok().map(|p| TauxConnus::de(&p)))
}

/// LA LECTURE D'UN BULLETIN DEPOSE QUI N'EST D'AUCUN ENGAGEMENT (la page des droits), ligne par ligne, par le meme chemin
/// qu'une paie importee ; sa paie entiere ne se refait pas : la page n'a ni la fiche ni la compagnie.
pub fn d_un_bulletin(cotisations: &[CotisationImprimee], remunerations_inconnues: &[String], situation: Situation) -> R<Comparaison> {
    let connus = taux_du_socle(situation.mois)?;
    let LignesLues { ecarts, mut non_rattachees, connus } = lignes_imprimees::lire(cotisations, situation, connus.as_ref())?;
    for l in remunerations_inconnues {
        if !non_rattachees.contains(l) {
            non_rattachees.push(l.clone());
        }
    }
    Ok(Comparaison {
        empreinte: Empreinte::des_octets(socle::ecriture::json_en_ligne(&(situation.mois, cotisations)).as_bytes()).courte(),
        mois: situation.mois,
        logiciel: situation.logiciel.cloned(),
        nature: None,
        statut: situation.statut,
        cadre: None,
        taux_atmp: None,
        ecarts: une_fois(ecarts),
        pas_refaite: None,
        non_rattachees,
        connus,
    })
}

/// CHAQUE DIFFERENCE UNE FOIS : ce que toute la paie dit deja, avec notre taux, sa ligne lue seule ne le redit pas ; et ce qui decoule d'une
/// difference n'en est pas une autre (Léandre, 24/12/2026, #1055) : le montant d'une part dont le taux ou la base differe,
/// la meme base sur plusieurs cotisations, un total du bulletin quand une cotisation de sa part differe.
fn une_fois(ecarts: Vec<Ecart>) -> Vec<Ecart> {
    use CeQuiDiffere as D;
    let a = |c: &RegroupementDeComparaison, d: D| ecarts.iter().any(|e| e.cotisation == *c && e.mesure.ce_qui_differe() == d);
    // Une cotisation differe-t-elle de la part `salarie` ? Une base, ou une cotisation d'un seul cote, touche les deux.
    let de_la_part = |salarie: bool| {
        ecarts.iter().filter(|e| !matches!(e.cotisation, RegroupementDeComparaison::Total(_))).any(|e| match e.mesure.ce_qui_differe() {
            D::TauxSalarie | D::MontantSalarie | D::CalculSalarie => salarie,
            D::TauxEmployeur | D::MontantEmployeur | D::CalculEmployeur => !salarie,
            D::Base | D::AbsenteDuBulletin | D::AbsenteDuCalcul => true,
        })
    };
    let mut gardes: Vec<Ecart> = Vec::new();
    for e in &ecarts {
        let d = e.mesure.ce_qui_differe();
        let decoule = match (&e.cotisation, d) {
            (RegroupementDeComparaison::Total(t), _) => de_la_part(*t != TotalDuBulletin::CotisationsPatronales),
            (c, D::MontantSalarie) => a(c, D::TauxSalarie) || a(c, D::Base) || a(c, D::CalculSalarie),
            (c, D::MontantEmployeur) => a(c, D::TauxEmployeur) || a(c, D::Base) || a(c, D::CalculEmployeur),
            _ => false,
        };
        let deja = gardes.iter().any(|g| (g.cotisation == e.cotisation && g.mesure.ce_qui_differe() == d) || matches!((g.mesure, e.mesure), (MesureDeLEcart::Base(Some(x)), MesureDeLEcart::Base(Some(y))) if x == y));
        if !decoule && !deja {
            gardes.push(e.clone());
        }
    }
    gardes
}

/// (leur - notre) / notre, a 4 decimales ; `None` quand le notre est nul.
pub(crate) fn relatif(leur: Montant, notre: Montant) -> Option<Coefficient> {
    (leur - notre).rapport(notre).map(|e| e.a_decimales(4))
}

/// Une raison de non-comparaison venue du calcul : sa sorte, par la classe du refus
/// (`SorteDeNonComparaison::du_calcul`, et `du_refus` pour l'effectif et le taux AT/MP).
fn a_refaire(c: &mut Suivi, raison: Echec) -> Echec {
    c.sorte = Some(SorteDeNonComparaison::du_calcul(&raison));
    raison
}

/// Ce que le calcul refuse de la saisie que les pieces ont donnee (une ligne que sa porte refuse : sa rubrique, sa
/// forme, ses garanties ; une nature sans proprietes ; aucune paie rendue) : `SaisieRefusee`.
fn refusee(c: &mut Suivi, raison: Echec) -> Echec {
    c.sorte = Some(SorteDeNonComparaison::SaisieRefusee);
    raison
}

/// Le spectacle de la paie qui ne se reconnait pas (aucune fiche ne le porte, ou son titre en designe plusieurs) : la
/// paie se comparera de nouveau quand une seule le portera.
fn non_reconnu(c: &mut Suivi, raison: Echec) -> Echec {
    c.sorte = Some(SorteDeNonComparaison::SpectacleNonReconnu);
    raison
}

/// Ce qu'aucune piece de la paie ne dit de son emploi (son statut, sa qualite de cadre) : la paie se compare quand une
/// piece neuve le dit, et rien ne part chez l'editeur. Aucune sorte ne dit exactement « une piece manque » sans partir ;
/// la plus proche, la compagnie qui la donnera, est `CaseDeLaCompagnie` (elle ne part pas, et se recompare).
fn taits_des_pieces(c: &mut Suivi, raison: Echec) -> Echec {
    c.sorte = Some(SorteDeNonComparaison::CaseDeLaCompagnie);
    raison
}

/// L'empreinte de la paie `mois` de l'engagement importe `imp` : ce qui la reconnait d'une comparaison a l'autre (son
/// salarie, ses bornes, son numero et ce que les pieces en disent, sans la date de l'import). UN CHAMP QUE L'IMPORT
/// AJOUTE A UNE PAIE DEJA RANGEE N'Y ENTRE PAS (`PaieVersee::abattement`, qu'un bulletin repris de nouveau pose sur la
/// paie : `routes::importation::ecrite::completer_par`) : la paie reste celle que le registre des paies comparees
/// reconnait, et ses rapports ne repartent pas.
pub fn empreinte(imp: &Importe, mois: Mois, p: &PaieVersee) -> EmpreinteCourte {
    let brut = imp.objet().carte();
    let graine = socle::ecriture::json_en_ligne(&(&brut.salarie, &brut.debut, &brut.fin, &brut.numero, mois, p.graine()));
    Empreinte::des_octets(graine.as_bytes()).courte()
}
