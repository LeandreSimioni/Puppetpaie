//! CE QUI ENTRE DANS LE CALCUL D'UNE PAIE, et rien d'autre : une variable typee par fait. Ce qui n'est pas ici, le calcul ne
//! le sait pas ; `engagement::calcul` les rassemble.

use alloc::string::String;
use droit::fiche::{DomicileFiscal, Statut};
use droit::forme_bareme::Pile;
use droit::natures::Nature;
use droit::plafond::{AnneeAnterieure, CumulDeLaPrevoyance, Plafonnement};
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresSupplementaires, Jours, Montant, Par};

use crate::deduction::DfsDuSalarie;

/// LES ENTREES DU CALCUL D'UNE PAIE.
pub struct Entrees<'a> {
    /// Le contrat que ses refus nomment.
    pub qui: String,
    // Le contrat.
    pub nature: &'a Nature,
    /// Les jours du contrat, que les plafonds journaliers et les heures d'un cachet multiplient.
    pub jours: Jours,
    /// Declare a la caisse des Conges Spectacles (`droit::caisse_conges::affilie`).
    pub caisse_des_conges: bool,
    pub salarie: SalarieDeLaPaie,
    /// Ce que paie chaque ligne de la carte.
    pub remuneration: &'a [Remuneration],
    // Le droit du jour.
    pub bareme: &'a Pile,
    pub smic: Par<Montant, Heures>,
    // Les plafonds.
    /// Le plafond de la paie, corrige a la quotite d'un temps partiel.
    pub plafond_urssaf: Montant,
    /// Le plafond que la sante d'un salarie paye au mois prend, sans la correction du temps partiel ; `None` : il n'est pas
    /// paye au mois.
    pub plafond_sante: Option<Montant>,
    /// Le plafond journalier de l'assiette des Conges Spectacles, quand un accord lie la compagnie.
    pub plafond_des_conges: Option<Par<Montant, Jours>>,
    /// Ce que la caisse des Conges Spectacles compte d'un salaire qu'un arret a fait perdre et qu'aucune ligne ne porte.
    pub perdu_aux_conges: Option<Montant>,
    // Ce qui precede la paie.
    /// Comment son plafond tient compte de l'annee.
    pub plafonnement: Plafonnement,
    /// Ce que les contrats d'intermittent precedents du meme mois ont cotise au plafond journalier.
    pub deja_dans_le_mois: DejaDansLeMois,
    /// La prevoyance de l'annee avant elle. Un refus (une paie d'avant qui ne se lit pas) ne vaut que si elle la lit.
    pub prevoyance_d_avant: R<CumulDeLaPrevoyance>,
    /// La retraite complementaire de l'annee avant elle ; `None` : elle ne se compte pas sur l'annee
    /// (`assiettes::retraite_sur_l_annee`).
    pub retraite_d_avant: Option<AnneeAnterieure>,
    // Les regimes particuliers.
    pub deduction: Option<DeductionDuSalarie>,
    pub apprenti: Option<Apprenti>,
    pub heures_en_plus: Option<HeuresEnPlus>,
    /// Ce que l'annee laisse encore non imposable du salaire d'un apprenti ou de la gratification d'un stagiaire (CGI 81
    /// bis) ; `None` : ni l'un ni l'autre. Un refus ne vaut que si la paie a un net imposable.
    pub reste_non_imposable: Option<R<Montant>>,
}

impl<'a> Entrees<'a> {
    /// Les lignes soumises a cotisations.
    pub(crate) fn soumises(&self) -> impl Iterator<Item = &'a Remuneration> {
        self.remuneration.iter().filter(|l| l.soumis)
    }

    /// LE BRUT de la paie : la somme de ses lignes soumises.
    pub fn brut(&self) -> Montant {
        brut(self.remuneration)
    }

    /// Celui que l'abattement de la CSG compte : sans les lignes qui n'en ont pas (`Remuneration::csg_sans_abattement`).
    pub(crate) fn brut_qui_s_abat(&self) -> Montant {
        self.soumises().filter(|l| !l.csg_sans_abattement).fold(Montant::ZERO, |a, l| a + l.montant)
    }

    /// Les heures des annexes 8 et 10 que ses lignes comptent.
    pub(crate) fn heures(&self) -> Heures {
        self.remuneration.iter().fold(Heures::ZERO, |a, l| a + l.heures_annexes)
    }

    /// CELLES QUE COMPTE LE SMIC D'UNE PAIE, celui que la DSN declare et celui d'un seuil : les heures payees a l'heure, et
    /// celles de ses cachets, forfaits sans duree, dans la limite d'une journee par jour du contrat (`heures_d_un_jour_sans_horaire` du
    /// bareme).
    pub(crate) fn heures_du_smic(&self) -> Heures {
        let hors_cachets = self.heures_hors_cachets();
        Heures::ZERO.max(hors_cachets + (self.heures() - hors_cachets).min(self.bareme.heures_d_un_jour_sans_horaire.heures * self.jours))
    }

    /// CELLES QUE LE SMIC PAIE : ses heures, sans ses cachets. « Les artistes dont la rémunération bénéficie d’une déduction
    /// forfaitaire spécifique qui ne sont pas dans le champ d’application de la réglementation relative au SMIC du fait de
    /// l'absence de réglementation relative à la durée du travail ne sont pas soumis aux règles relatives à l’assiette minimum »
    /// (BOSS, frais professionnels, § 2230, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`) : un
    /// cachet est un forfait sans duree ; une heure, un service de repetition en ont une.
    pub(crate) fn heures_hors_cachets(&self) -> Heures {
        self.remuneration.iter().filter(|l| !l.au_cachet).fold(Heures::ZERO, |a, l| a + l.heures_annexes)
    }

    /// Les remboursements de frais que la deduction forfaitaire specifique reintegre : sans deduction, aucun.
    pub(crate) fn frais_reintegres(&self) -> Montant {
        self.deduction.iter().map(|d| d.reintegres).sum()
    }
}

/// Le brut soumis que paient les lignes `lignes`.
pub fn brut(lignes: &[Remuneration]) -> Montant {
    lignes.iter().filter(|l| l.soumis).fold(Montant::ZERO, |a, l| a + l.montant)
}

/// Ce que le calcul lit du salarie : son statut, son domicile fiscal, s'il est cadre.
#[derive(Debug, Clone, Copy)]
pub struct SalarieDeLaPaie {
    pub statut: Option<Statut>,
    pub domicile: DomicileFiscal,
    pub cadre: bool,
}

/// CE QUE LE CALCUL LIT D'UNE LIGNE DE REMUNERATION : son montant, ses heures, et ce que sa rubrique en fait.
#[derive(Debug, Clone)]
pub struct Remuneration {
    pub montant: Montant,
    pub heures_annexes: Heures,
    /// Payee au cachet, donc « forfaitairement » (convention 3090, annexe I, art. 1.1) : elle ne paie pas une duree.
    pub au_cachet: bool,
    pub soumis: bool,
    pub imposable: bool,
    /// Ce que la ligne apporte a l'assiette des Conges Spectacles : son montant, ce qu'une maladie en retire, ou rien.
    pub aux_conges_spectacles: Montant,
    pub salaire_de_base: bool,
    /// Une absence, son maintien : ce que le salaire retabli ne compte pas.
    pub retabli: bool,
    /// Une prime que la DSN declare a part (bloc 52).
    pub prime_declaree: bool,
    /// Recue en nature, pas en argent.
    pub en_nature: bool,
    /// Un revenu qui ne cotise pas (une indemnite), que le montant net social compte ; ni frais, ni tresorerie.
    pub revenu_hors_du_brut: bool,
    /// L'indemnite d'activite partielle : elle a sa CSG et sa CRDS (`remplacement`).
    pub revenu_de_remplacement: bool,
    /// La gratification d'un stagiaire dans la franchise, en argent ou en nature.
    pub gratification: bool,
    /// L'assiette du prelevement a la source des indemnites journalieres que la compagnie subrogee reverse par cette ligne.
    pub ij_subrogees: Option<Montant>,
    /// La CSG et la CRDS s'y prennent sans abattement, qu'elle cotise ou non (`RubriqueDuMois::csg_sans_abattement`).
    pub csg_sans_abattement: bool,
    /// L'indemnite d'une rupture conventionnelle ou d'une mise a la retraite, exclue des cotisations : l'employeur y paie sa
    /// contribution (`rupture`).
    pub contribution_de_rupture: bool,
}

/// CE QUE LES CONTRATS PRECEDENTS DU MEME MOIS ONT COTISE, tranche par tranche, au plafond journalier.
#[derive(Debug, Clone, Copy)]
pub struct DejaDansLeMois {
    pub t1: Montant,
    pub t1_et_t2: Montant,
    pub apec: Montant,
    pub t1_et_tranche_b: Montant,
}

impl DejaDansLeMois {
    /// Aucun contrat ne precede celui-ci dans le mois.
    pub const RIEN: DejaDansLeMois = DejaDansLeMois { t1: Montant::ZERO, t1_et_t2: Montant::ZERO, apec: Montant::ZERO, t1_et_tranche_b: Montant::ZERO };
}

/// La deduction forfaitaire specifique que le salarie exerce, les frais qu'elle reintegre dans l'assiette, et ce que
/// l'annee a deja deduit.
#[derive(Debug, Clone)]
pub struct DeductionDuSalarie {
    pub dfs: DfsDuSalarie,
    pub reintegres: Montant,
    pub deja: Montant,
}

/// L'exoneration d'un apprenti, et si la compagnie n'atteint pas onze salaries.
#[derive(Debug, Clone, Copy)]
pub struct Apprenti {
    pub exoneration: droit::contrat_d_apprentissage::Exoneration,
    pub moins_de_onze: bool,
}

/// LES HEURES EN PLUS QUE LA PAIE REMUNERE, supplementaires et complementaires.
#[derive(Debug, Clone, Copy)]
pub struct HeuresEnPlus {
    pub remuneration: Montant,
    pub heures: Heures,
    pub supplementaires: HeuresSupplementaires,
    /// La compagnie a-t-elle vingt salaries ou plus ?
    pub au_moins_vingt: bool,
    /// Ce que l'annee a deja exonere d'impot avant ce mois.
    pub deja: Montant,
}
