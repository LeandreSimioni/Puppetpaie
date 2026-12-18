//! CE QU'UNE PAIE VALIDEE APPORTE A L'ANNEE CIVILE DE SON SALARIE (`ApportALAnnee`) : chaque cumul de l'annee que lit la
//! paie d'un mois suivant (la deduction forfaitaire specifique, les trajets, les kilometres, les heures supplementaires,
//! l'exonere des heures en plus, la masse du plafond et celle de la retraite d'un intermittent), compte une fois, quand
//! la paie se calcule pour s'ecrire (`etats::calculer_les_rangs`), et ecrit avec sa page (`paie_ecrite::PaieEcrite::annee`).
//! Le fichier des paies d'un mois en tient la copie, `apports/AAAA-MM.json` (`paies::FichierDesApports`), que la seule
//! ecriture des paies (`paies::ecrire`) refait avec lui : un cumul de l'annee lit ces petits fichiers, sans relire une
//! paie (`conges::cumul_de_l_annee` et les autres, par `variables::VariablesDUnePaie::apports`).

use serde::{Deserialize, Serialize};

use socle::date::{Jour, PeriodeOuverte};
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, Unites};

use crate::calcul::Paie;

/// CE QU'UNE PAIE VALIDEE APPORTE A L'ANNEE : ce que chaque cumul de l'annee lit d'elle, tel qu'elle l'a paye ou
/// applique. La periode qu'elle paie (`periode`) dit ce qui est deja paye ici (`etats::IdentiteDePaie::payee_par`) : une
/// paie reprise d'un ancien logiciel qu'elle paie aussi n'est pas lue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportALAnnee {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) periode: Option<PeriodeOuverte>,
    /// La deduction forfaitaire specifique retenue (`conges::dfs_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) deduction_forfaitaire: Montant,
    /// La part du forfait mobilites durables restee hors assiette, et la prise en charge obligatoire de l'abonnement
    /// (`conges::transports_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) forfait_mobilites: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) abonnement: Montant,
    /// Les kilometres payes en indemnite kilometrique, ligne par ligne, chacun au jour dont la fiche dit le vehicule
    /// (`conges::kilometres_des_mois_anterieurs`).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub(crate) kilometres: Vec<KilometresPayes>,
    /// Les heures supplementaires payees (`conges::heures_supplementaires_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) heures_supplementaires: Heures,
    /// Le montant net des heures en plus exonere d'impot (`conges::exonere_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) heures_en_plus_exonerees: Montant,
    /// Ce qu'elle ajoute a la masse du plafond de l'annee, partie de rien (`calcul::ajouter_a_l_annee`) : rien pour la
    /// paie d'un artiste.
    pub(crate) plafond: droit::plafond::AnneeAnterieure,
    /// Ce qu'elle ajoute a l'annee de la retraite complementaire, partie de rien (`calcul::ajouter_a_la_retraite_de_l_annee`) ;
    /// seule celle d'un contrat d'intermittent (pas paye au mois) l'a.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retraite: Option<droit::plafond::AnneeAnterieure>,
    /// Ce qu'elle ajoute a ce que compte la limite d'exclusion de la prevoyance (`calcul::ajouter_a_la_prevoyance_de_l_annee`).
    /// Toute paie l'ecrit ; l'apport d'une paie ecrit avant que le calcul compte la limite ne le dit pas, et se refait une
    /// fois (`etats::donner_leur_apport_aux_pages`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prevoyance: Option<droit::plafond::CumulDeLaPrevoyance>,
}

/// DES KILOMETRES PAYES EN INDEMNITE KILOMETRIQUE, et le jour dont la fiche du salarie dit le vehicule : le premier jour de
/// leur ligne, sinon le dernier du mois (comme `crate::kilometres_au_bareme`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KilometresPayes {
    pub(crate) jour: Jour,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) kilometres: Unites,
}

/// CE QUE LE SALARIE A RECU UN MOIS D'AVANT, TEL QUE LES CUMULS DE L'ANNEE LE LISENT (`etats::apports_du_mois`), sans
/// relire une paie : ce qui lui a ete verse (`versees` : l'apport de chaque paie validee, puis chaque paie reprise d'un
/// ancien logiciel qu'aucune d'elles ne paie aussi) ; ce qui fait masse pour le plafond (`regularisees` : chaque paie
/// validee qui se regularise, puis chaque versement de rappels) ; ce qui fait l'annee de la retraite d'un intermittent
/// (`intermittentes` : ses paies et versements de contrats d'intermittent). Chaque lecture garde son refus a elle.
#[derive(Debug)]
pub struct ApportsDUnMois {
    pub(crate) versees: R<Vec<VerseeDansLAnnee>>,
    pub(crate) regularisees: R<Vec<droit::plafond::AnneeAnterieure>>,
    pub(crate) intermittentes: R<Vec<droit::plafond::AnneeAnterieure>>,
}

/// UNE PAIE VERSEE UN MOIS D'AVANT, TELLE QU'UN CUMUL DE L'ANNEE LA LIT : l'apport d'une paie validee ici, ou une paie
/// reprise d'un ancien logiciel telle que ses pieces la disent (`importe::PaieReprise`).
#[derive(Debug, Clone)]
pub enum VerseeDansLAnnee {
    Validee(Box<ApportALAnnee>),
    Reprise(crate::importe::PaieReprise),
}

impl VerseeDansLAnnee {
    /// La cle de la reprise des cumuls de l'annee (`droit::fiche::RepriseDesCumuls`), que seule une paie reprise donne.
    pub(crate) fn reprise_des_cumuls(&self) -> Option<droit::fiche::RepriseDesCumuls> {
        match self {
            VerseeDansLAnnee::Validee(_) => None,
            VerseeDansLAnnee::Reprise(r) => Some(r.paie.reprise_des_cumuls()),
        }
    }
}

impl ApportALAnnee {
    /// CE QUE LA PAIE `p` APPORTE A L'ANNEE, `intermittent` : son contrat n'est pas paye au mois. `regles` : celles des
    /// rubriques de la compagnie ; `ctx`, celui du mois de la paie, d'ou se reprend la pile sur laquelle elle s'est
    /// calculee (`calcul::pile_de_la_paie`). Ce que la paie ne dit pas (ses kilometres, une assiette) est un defaut du
    /// logiciel, qui remonte.
    pub(crate) fn de_la_paie(ctx: &droit::contexte::Contexte, p: &Paie, intermittent: bool, regles: &droit::catalogue::Regles) -> R<ApportALAnnee> {
        let mois = p.engagement.mois;
        let de = |code: &droit::catalogue::RegleDeRubrique| -> Montant { p.remuneration.iter().filter(|l| regles.de(&l.code) == *code).map(|l| l.montant).sum() };
        let mut kilometres = Vec::new();
        for l in p.engagement.lignes.iter().filter(|l| regles.de(l.rubrique()) == crate::INDEMNITE_KILOMETRIQUE) {
            let km = match l.frais().and_then(|f| f.quantite) {
                Some(crate::ligne::QuantiteDeLigne::Unites(u)) => u,
                _ => {
                    return Err(socle::echec::erreur(
                        socle::echec::Classe::DefautDuLogiciel,
                        format!(
                            "Indemnité kilométrique de {} : la paie de {} ne dit pas les kilomètres qu'elle a payés : le signaler au développeur.",
                            p.engagement.qui(),
                            mois.libelle(socle::mois::Graphie::Accentuee)
                        ),
                    ))
                }
            };
            let jour = match l.dates().first() {
                Some(d) => d.jour(),
                None => mois.dernier_jour(),
            };
            kilometres.push(KilometresPayes { jour, kilometres: km });
        }
        use droit::assiette::Assiette::HeuresEnPlusExonere;
        let exonere = p.bases.get(&HeuresEnPlusExonere).map(|x| x.en_euros(HeuresEnPlusExonere)).transpose()?;
        let mut plafond = droit::plafond::AnneeAnterieure::debut();
        crate::calcul::ajouter_a_l_annee(&mut plafond, p)?;
        let retraite = match intermittent {
            true => {
                let mut r = droit::plafond::AnneeAnterieure::debut();
                crate::calcul::ajouter_a_la_retraite_de_l_annee(&mut r, p)?;
                Some(r)
            }
            false => None,
        };
        let mut prevoyance = droit::plafond::CumulDeLaPrevoyance::RIEN;
        crate::calcul::ajouter_a_la_prevoyance_de_l_annee(&mut prevoyance, ctx, p)?;
        Ok(ApportALAnnee {
            periode: crate::etats::IdentiteDePaie::d_une_paie(p).periode,
            deduction_forfaitaire: p.deduction_forfaitaire.iter().fold(Montant::ZERO, |a, d| a + d.montant),
            forfait_mobilites: de(&crate::FORFAIT_MOBILITES),
            abonnement: de(&crate::ABONNEMENT_TRANSPORT),
            kilometres,
            heures_supplementaires: crate::heures_en_plus::supplementaires_payees(&p.remuneration, regles)?,
            heures_en_plus_exonerees: exonere.into_iter().fold(Montant::ZERO, |a, x| a + x),
            plafond,
            retraite,
            prevoyance: Some(prevoyance),
        })
    }
}
