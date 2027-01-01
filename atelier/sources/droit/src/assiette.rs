//! LES ASSIETTES DU CALCUL : ce sur quoi une cotisation se calcule (`base` d'une rubrique ou d'une cotisation du bareme,
//! `base78` d'une cotisation de la DSN), et les montants qu'une paie garde a cote d'elles pour la DSN (`Paie::bases`).
//! Une liste fermee, declaree une fois : chaque assiette et son nom, le seul endroit ou il s'ecrit, celui des baremes
//! livres et des paies ecrites. Un bareme qui nomme une assiette que la liste n'a pas se refuse a sa lecture.

use crate::grammaire::Sur;
use serde::{Deserialize, Serialize};
use socle::fichiers::repr;

macro_rules! assiettes {
    ($( $(#[$va:meta])* $v:ident = $nom:literal, )*) => {
        /// UNE ASSIETTE DU CALCUL (voir le module).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Assiette {
            $( $(#[$va])* $v, )*
        }

        impl Assiette {
            pub const TOUTES: &'static [Assiette] = &[ $( Assiette::$v, )* ];

            /// Son nom, le seul endroit ou il s'ecrit.
            pub fn nom(self) -> &'static str {
                match self { $( Assiette::$v => $nom, )* }
            }
        }
    };
}

assiettes! {
    /// Le brut soumis.
    Brut = "brut",
    /// Le brut des rubriques que le catalogue met dans l'assiette des Conges Spectacles, d'un contrat declare a la caisse.
    BrutCs = "brut_cs",
    /// L'assiette de la CSG et de la CRDS.
    Csg = "csg",
    /// L'indemnite d'activite partielle abattue, l'assiette de sa CSG et de sa CRDS ; et ce que le salaire minimum en retire
    /// (`calcul::remplacement`).
    CsgRemplacement = "csg_remplacement",
    CsgRemplacementEcretee = "csg_remplacement_ecretee",
    /// Le brut majore pour les caisses de conges (CSS L. 243-1-3, D. 243-0-2).
    BrutX115 = "brut_x115",
    BrutX110 = "brut_x110",
    /// Le brut, et ses formes majorees, apres la deduction forfaitaire specifique.
    BrutDfs = "brut_dfs",
    BrutX115Dfs = "brut_x115_dfs",
    BrutX110Dfs = "brut_x110_dfs",
    /// Les tranches d'un intermittent, sur son plafond journalier.
    T1Journaliere = "t1_journaliere",
    T2Journaliere = "t2_journaliere",
    T2PrevoyanceJournaliere = "t2_prevoyance_journaliere",
    Apec = "apec",
    ApecT2Journaliere = "apec_t2_journaliere",
    Cet = "cet",
    /// Les tranches de la retraite complementaire d'un intermittent sur le plafond de l'annee, et sa CET (Audiens,
    /// Parametres : « ce sont les plafonds annuels qui doivent etre retenus, quelle que soit la duree du travail » ;
    /// circulaire Agirc-Arrco 2018-09-DC, annexe A, art. 1 : « dans les limites annuelles des assiettes T1 et T2 ») :
    /// `droit::plafond::tranches_sous_le_plafond_annuel`, sur la remuneration que la retraite compte, abattue quand la
    /// deduction forfaitaire specifique abat la retraite.
    T1Annuelle = "t1_annuelle",
    T2Annuelle = "t2_annuelle",
    CetAnnuelle = "cet_annuelle",
    /// Les tranches d'un salarie paye au mois, sur le plafond de sa periode.
    T1Mensuelle = "t1_mensuelle",
    T1MensuelleX115 = "t1_mensuelle_x115",
    T2Mensuelle = "t2_mensuelle",
    ApecMensuelle = "apec_mensuelle",
    CetMensuelle = "cet_mensuelle",
    T1T2Mensuelle = "t1_t2_mensuelle",
    T2Conventionnelle = "t2_conventionnelle",
    /// Le plafond de la periode sans la correction du temps partiel : l'assiette du forfait de sante.
    PssPeriode = "pss_periode",
    /// Le brut dans la limite de quatre plafonds : le chomage et l'AGS.
    BrutChomage = "brut_chomage",
    /// Le brut d'un intermittent dans la limite de son plafond, et sa forme majoree ; et apres la deduction forfaitaire.
    BrutPlafonne = "brut_plafonne",
    BrutX115Plafonne = "brut_x115_plafonne",
    BrutPlafonneDfs = "brut_plafonne_dfs",
    BrutX115PlafonneDfs = "brut_x115_plafonne_dfs",
    /// Les contributions de l'employeur aux garanties collectives de prevoyance et de sante de la paie : l'assiette du
    /// forfait social (CSS L. 137-15 ; BOSS, protection sociale complementaire, § 50), que la paie ne porte que si la
    /// compagnie le doit (`Pile::forfait_social_est_du`), que le salarie va a la CSG (BOSS, assiette generale, § 430) et
    /// qu'il n'est pas nul.
    ForfaitSocial = "forfait_social",
    /// Ce que l'indemnite d'une rupture conventionnelle ou d'une mise a la retraite n'a pas fait cotiser : l'assiette de la
    /// contribution de l'employeur (CSS L. 137-12, `calcul::rupture`), que la paie ne porte que si elle n'est pas nulle.
    ContributionDeRupture = "contribution_de_rupture",
    /// Une base de la DSN qui ne porte aucune assiette : elle vaut zero. Le calcul ne l'ecrit jamais dans une paie.
    Zero = "zero",
    /// Les deux termes du rapport du SMIC d'un mois d'absence (S21.G00.51, types 028 et 029).
    RemunerationPercueHorsEna = "remuneration_percue_hors_ena",
    RemunerationHabituelleHorsEna = "remuneration_habituelle_hors_ena",
    /// Les heures en plus d'un salarie paye au mois : leur remuneration, leur nombre, leur montant net exonere d'impot
    /// (S21.G00.58.003 = 01).
    HeuresEnPlus = "heures_en_plus",
    HeuresEnPlusHeures = "heures_en_plus_heures",
    HeuresEnPlusExonere = "heures_en_plus_exonere",
    /// L'assiette de la CSG de celles que l'impot exonere.
    CsgDesHeuresExonerees = "csg_des_heures_exonerees",
    /// La part du brut d'un apprenti sous le plafond de son exoneration (S21.G00.81.003 du code 109), et ce qui, de son
    /// salaire, n'est pas imposable (S21.G00.50.011).
    ApprentiExonere = "apprenti_exonere",
    ApprentiNonImposable = "apprenti_non_imposable",
    /// Le brut d'un apprenti que la compagnie, sous onze salaries, ne soumet ni a la taxe d'apprentissage ni a la
    /// taxe sur les salaires (`calcul::calculer`).
    ApprentiSansTaxes = "apprenti_sans_taxes",
    /// Les indemnites journalieres que la compagnie subrogee reverse, et leur assiette du prelevement a la source.
    IjSubrogeesNettes = "ij_subrogees_nettes",
    IjSubrogeesAssiettePas = "ij_subrogees_assiette_pas",
}

impl Assiette {
    /// LA PART DE LA REMUNERATION QU'ELLE PREND, celle qu'un texte dit d'un taux ; aucune : une assiette a elle.
    pub fn prise_sur(self) -> Option<Sur> {
        match self {
            Assiette::Brut | Assiette::BrutDfs | Assiette::BrutX115 | Assiette::BrutX115Dfs | Assiette::BrutX110 | Assiette::BrutX110Dfs | Assiette::BrutCs => Some(Sur::TouteLaRemuneration),
            Assiette::Csg | Assiette::CsgRemplacement | Assiette::CsgRemplacementEcretee | Assiette::CsgDesHeuresExonerees => Some(Sur::TouteLaRemuneration),
            Assiette::T1Journaliere | Assiette::T1Mensuelle | Assiette::T1MensuelleX115 | Assiette::T1Annuelle => Some(Sur::Tranche1),
            Assiette::BrutPlafonne | Assiette::BrutPlafonneDfs | Assiette::BrutX115Plafonne | Assiette::BrutX115PlafonneDfs => Some(Sur::Tranche1),
            Assiette::T2Journaliere | Assiette::T2Mensuelle | Assiette::T2Annuelle => Some(Sur::Tranche2),
            Assiette::T2PrevoyanceJournaliere | Assiette::T2Conventionnelle => Some(Sur::Tranche2DeLaPrevoyance),
            Assiette::Cet | Assiette::CetMensuelle | Assiette::CetAnnuelle | Assiette::T1T2Mensuelle => Some(Sur::Tranches1Et2),
            Assiette::BrutChomage | Assiette::Apec | Assiette::ApecMensuelle => Some(Sur::AssietteDuChomage),
            Assiette::ForfaitSocial => Some(Sur::ContributionsDePrevoyance),
            _ => None,
        }
    }

    /// SE PREND-ELLE SUR CE QUE DIT LE TEXTE D'UN TAUX ? L'assiette d'un jour se partage entre deux lignes.
    pub fn se_prend_sur(self, sur: Sur) -> bool {
        self.prise_sur() == Some(sur) || matches!((self, sur), (Assiette::T1Journaliere | Assiette::ApecT2Journaliere, Sur::AssietteDuChomage))
    }

    /// SA VALEUR EST-ELLE DES HEURES (le nombre des heures en plus d'un salarie paye au mois, S21.G00.58) ? Toute autre
    /// est des euros.
    pub fn en_heures(self) -> bool {
        matches!(self, Assiette::HeuresEnPlusHeures)
    }

    /// SA FORME APRES LA DEDUCTION FORFAITAIRE SPECIFIQUE, quand elle en a une : le brut abattu, et les assiettes
    /// majorees et plafonnees qui partent de lui (lettre circulaire Acoss 2013-019, annexe 1, R6 ;
    /// `atelier/reference/sources/majoration-caisses-conges/`, `atelier/reference/sources/dfs/`). Les tranches de l'annee
    /// d'un intermittent sont leur propre forme abattue : elles se comptent deja sur la remuneration que la retraite
    /// compte, abattue quand la deduction abat la retraite (`engagement::calcul`, 7.6).
    pub fn abattue(self) -> Option<Assiette> {
        match self {
            Assiette::T1Annuelle | Assiette::T2Annuelle | Assiette::CetAnnuelle => Some(self),
            Assiette::Brut => Some(Assiette::BrutDfs),
            Assiette::BrutX115 => Some(Assiette::BrutX115Dfs),
            Assiette::BrutX110 => Some(Assiette::BrutX110Dfs),
            Assiette::BrutPlafonne => Some(Assiette::BrutPlafonneDfs),
            Assiette::BrutX115Plafonne => Some(Assiette::BrutX115PlafonneDfs),
            _ => None,
        }
    }
}

/// Dans l'ordre de leurs noms : une table indexee par elle s'ecrit comme quand son nom etait un texte.
impl Ord for Assiette {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        self.nom().cmp(autre.nom())
    }
}

impl PartialOrd for Assiette {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl std::fmt::Display for Assiette {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

impl Serialize for Assiette {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl<'de> Deserialize<'de> for Assiette {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let nom = String::deserialize(d)?;
        Assiette::TOUTES.iter().copied().find(|a| a.nom() == nom).ok_or_else(|| {
            let mut connues: Vec<&str> = Assiette::TOUTES.iter().map(|a| a.nom()).collect();
            connues.sort();
            serde::de::Error::custom(format!("Assiette inconnue : {}. Connues : {}.", repr(&nom), connues.join(", ")))
        })
    }
}

impl socle::valeur_de_texte::Designation for Assiette {}
