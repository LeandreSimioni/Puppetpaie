//! LES PORTES PAR OU UN CALCUL LIT CE QUE SA COMPAGNIE A ECRIT HORS DE SES FICHES ET DE SES ENGAGEMENTS (ses versements
//! de rappels, ses pieces importees, ses imprevus : `VariablesDeLaCompagnie`), ouverte a l'entree d'un geste
//! ou d'une lecture et recue de son appelant par tout ce que ce calcul traverse, ET LE PANIER D'UNE PAIE
//! (`VariablesDUnePaie`) : le passe de son salarie, rempli d'avance sur les mois qu'elle lit (`mois_lus`, `panier`) ;
//! ce qui ne se lit pas ne refuse que le calcul qui s'en sert.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use droit::contexte::{Contexte, IdSalarie, LuDeLaCompagnie};
use socle::echec::R;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::{EnValidation, PaieAnterieure};
use crate::imprevus::Imprevu;

/// CE QU'UN CALCUL LIT DE CE QUE SA COMPAGNIE A ECRIT HORS DE SES FICHES, par sa seule porte
/// (`variables_de_la_compagnie`) : ses versements de rappels (`paies`), ses pieces importees (`importe`) et ses imprevus
/// (`imprevus`), lus par leur lecteur a chaque demande. Ses engagements et la saisie de ses mois, le calcul les lit au
/// stock (`stock::Stock::du_dossier`) ; son catalogue des rubriques et ses metiers crees, au `Contexte`
/// (`droit::contexte::LuDeLaCompagnie`). Elle porte aussi, en valeur, la validation sous laquelle le calcul se fait
/// (`etats::EnValidation` : aucune a l'entree d'un geste), que tout ce qu'il traverse recoit avec elle.
#[derive(Clone)]
pub struct VariablesDeLaCompagnie {
    lu: Arc<LuDeLaCompagnie>,
    validation: EnValidation,
}

/// LA PORTE DE CE QUE LA COMPAGNIE LUE `lu` A ECRIT, a l'entree d'un geste ou d'une lecture : elle ne lit rien, et ne
/// refuse rien ; aucune validation n'y est en cours.
pub fn variables_de_la_compagnie(lu: &Arc<LuDeLaCompagnie>) -> VariablesDeLaCompagnie {
    VariablesDeLaCompagnie { lu: lu.clone(), validation: EnValidation::aucune() }
}

impl VariablesDeLaCompagnie {
    /// La validation sous laquelle le calcul se fait (`EnValidation::aucune` hors d'une validation).
    pub(crate) fn validation(&self) -> &EnValidation {
        &self.validation
    }

    /// La meme porte, le calcul se faisant sous la validation `validation`.
    pub(crate) fn sous(&self, validation: EnValidation) -> VariablesDeLaCompagnie {
        VariablesDeLaCompagnie { lu: self.lu.clone(), validation }
    }

    /// LES VERSEMENTS DE RAPPELS DE `mois`, chacun avec son salarie et son contrat (`paies::versements_du_mois`).
    pub(crate) fn versements_du_mois(&self, mois: Mois) -> R<Vec<(IdSalarie, crate::numeros::NumeroContrat, crate::rappel::Versement)>> {
        crate::paies::versements_du_mois(&self.lu.racine, mois)
    }

    /// LES PAIES DU SALARIE `salarie` DE `mois` REPRISES D'UN ANCIEN LOGICIEL (`importe::reprises_du_salarie`).
    pub(crate) fn reprises_du_salarie(&self, mois: Mois, salarie: &IdSalarie) -> R<Vec<crate::importe::PaieReprise>> {
        crate::importe::reprises_du_salarie(&self.lu, mois, salarie)
    }

    /// L'ENGAGEMENT IMPORTE QUE LA CARTE `carte` CONTINUE ICI, s'il en est un (`importe::continue_par`).
    pub fn importe_que_continue(&self, carte: &crate::saisie::Carte) -> R<Option<crate::importe::Importe>> {
        crate::importe::continue_par(&self.lu, carte)
    }

    /// LES IMPREVUS DU SALARIE `cle` (la cle de sa fiche), tels que le magasin les range (`imprevus::du_salarie`, qui
    /// note leur lecture).
    pub fn imprevus_du_salarie(&self, cle: &IdSalarie) -> R<Vec<Imprevu>> {
        crate::imprevus::du_salarie(&self.lu.racine, cle)
    }

    /// Les imprevus du salarie `fiche` (la cle de sa fiche, ou le refus de qui n'en a pas), leur lecture notee quand on
    /// s'en sert (`imprevus::lus_du_salarie`) : ceux que porte le panier d'une paie, et que recoit qui construit sa fiche
    /// hors de son calcul (`calcul::fiche_de_l_engagement`). Sans fiche, le refus se garde pour qui s'en sert.
    pub(crate) fn imprevus_lus(&self, fiche: R<IdSalarie>) -> crate::imprevus::ImprevusLus {
        match fiche {
            Ok(cle) => crate::imprevus::lus_du_salarie(&self.lu.racine, &cle),
            Err(e) => crate::imprevus::ImprevusLus::refus(e),
        }
    }

}

/// LES MOIS D'AVANT QUE LIT LA PAIE D'UN ENGAGEMENT DE `mois`, et eux seuls : ceux de son annee civile avant lui. Les
/// cumuls de l'annee les parcourent tous (`conges::cumul_de_l_annee`, les transports, les kilometres, le plafond, la
/// retraite, les heures en plus), quelle que soit la ligne qui les demande : le versé de l'annee se prend entier. Les
/// lecteurs du passe qui ne sont pas la paie d'un engagement disent leurs mois eux-memes, chacun par sa regle (le
/// compteur de conges, `conges::avant_le_mois` ; le solde, `solde::bruts_precedents` ; les indemnites journalieres,
/// `maintien::ij_de_principe`).
pub(crate) fn mois_lus(mois: Mois) -> BTreeSet<Mois> {
    mois.annee().les_mois().into_iter().filter(|m| *m < mois).collect()
}

/// LE PANIER DU SALARIE `salarie` (la cle de sa fiche), REMPLI D'AVANCE sur les mois `lus` : le passe de chacun
/// (`etats::passe_du_mois`, sa relecture faite une fois par geste), et son refus a lui. Le remplir ne note rien au
/// registre du calcul qui le demande (`passe_du_mois` se fait sous un registre ecarte) : le calcul note ce qu'il en lit, quand il le lit (`VariablesDUnePaie::lue`).
pub(crate) fn panier<'c>(ctx: &Contexte, compagnie: &'c VariablesDeLaCompagnie, salarie: &IdSalarie, lus: BTreeSet<Mois>) -> VariablesDUnePaie<'c> {
    let passe = lus.into_iter().map(|m| (m, crate::etats::passe_du_mois(ctx, compagnie, m, salarie))).collect();
    let imprevus = compagnie.imprevus_lus(ctx.fiche_de(salarie).map(|f| f.id));
    VariablesDUnePaie { salarie: salarie.clone(), passe, du_mois: &[], imprevus }
}

/// CE QU'UN CALCUL LIT DU PASSE DE SON SALARIE, rempli d'avance (`panier`) : pour chacun des mois qu'il lit (`mois_lus`),
/// le passe de ce mois (`PasseDUnMois`) ou son refus ; les paies du mois meme qui precedent la sienne (`du_mois`) ; et les
/// imprevus du salarie (`imprevus`). Le calcul n'a pas d'autre porte. Un mois qu'il n'a pas n'a pas ete demande : le
/// lire est un defaut du logiciel, qui nomme le mois.
#[derive(Clone)]
pub struct VariablesDUnePaie<'c> {
    /// Le salarie : la cle de sa fiche.
    salarie: IdSalarie,
    passe: BTreeMap<Mois, R<Arc<PasseDUnMois>>>,
    /// Les paies des cartes validees du mois qui precedent la paie, dans l'ordre de la saisie (`engagement::charger_donnees`),
    /// puis les periodes de son mois deja calculees (`calcul::calculer_du_mois`) ; aucune pour qui ne calcule pas une paie.
    du_mois: &'c [Paie],
    /// Les imprevus du salarie (la cle de sa fiche), leur lecture notee quand le calcul s'en sert.
    imprevus: crate::imprevus::ImprevusLus,
}

/// CE QUE LE SALARIE A RECU UN MOIS D'AVANT, tel que les calculs le lisent, rempli d'avance (`etats::passe_du_mois`) :
/// ses paies validees, relues ; ce qui lui a ete verse (ses paies validees, puis celles reprises d'un ancien logiciel
/// qu'aucune d'elles ne paie aussi) ; celles qui se regularisent (le statut de leur paie, ou d'avance celui
/// de leur fiche, n'est pas celui d'un artiste, `etats::se_regularise_d_avance`) et celles d'intermittent (un contrat qui n'est pas paye au mois), chacune avec ses versements de rappels.
/// Chaque lecture garde son refus a elle, et ce qu'elle note au registre du calcul qui la lit. Chaque paie validee relue
/// s'y garde a son rang (`relues`) : la derniere paie d'un contrat fini, base de son versement de rappels, s'y prend
/// (`etats::derniere_paie`).
pub struct PasseDUnMois {
    pub(crate) validees: R<LectureDuPasse<Paie>>,
    pub(crate) versees: R<LectureDuPasse<PaieAnterieure>>,
    pub(crate) regularisees: R<LectureDuPasse<Paie>>,
    pub(crate) intermittentes: R<LectureDuPasse<Paie>>,
    pub(crate) relues: BTreeMap<crate::saisie::RangDansLeMois, R<Paie>>,
}

/// Une lecture du passe d'un mois : ses paies, et ce que le calcul qui la lit note au registre (`noter_lecture`). Elle
/// double `socle::fichiers::Notee` (une valeur et ce que sa composition a lu), dont le registre ne se tire pas encore
/// d'une valeur gardee par geste : une seule notion au lot 5.
pub(crate) struct LectureDuPasse<T> {
    pub(crate) paies: Vec<T>,
    pub(crate) notes: Vec<(droit::contexte::CleLue, socle::fichiers::ValeurLue)>,
}

impl<'c> VariablesDUnePaie<'c> {
    /// Le salarie dont elle lit le passe.
    pub(crate) fn salarie(&self) -> &IdSalarie {
        &self.salarie
    }

    /// Le meme panier, les paies `du_mois` du mois meme precedant la paie.
    pub(crate) fn apres(self, du_mois: &'c [Paie]) -> VariablesDUnePaie<'c> {
        VariablesDUnePaie { du_mois, ..self }
    }

    /// Les paies du mois meme qui precedent la paie (`du_mois`).
    pub(crate) fn du_mois(&self) -> &[Paie] {
        self.du_mois
    }

    /// LES IMPREVUS DU SALARIE (`imprevus::ImprevusLus`) : leur lecture se note au registre du calcul qui s'en sert.
    pub(crate) fn imprevus(&self) -> &crate::imprevus::ImprevusLus {
        &self.imprevus
    }

    /// LA LECTURE `vue` DU PASSE DE `m`, qui note ce qu'elle a lu au registre du calcul.
    fn lue<T: Clone>(&self, m: Mois, vue: impl Fn(&PasseDUnMois) -> &R<LectureDuPasse<T>>) -> R<Vec<T>> {
        let passe = self.passe.get(&m).ok_or_else(|| {
            socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!("Défaut du logiciel : le calcul lit les paies de {} que son panier n'a pas : le signaler au développeur.", m.libelle(socle::mois::Graphie::Accentuee)),
            )
        })?;
        let lue = vue(passe.as_ref().map_err(Clone::clone)?).as_ref().map_err(Clone::clone)?;
        for (cle, valeur) in &lue.notes {
            socle::fichiers::noter_lecture(cle, valeur.clone());
        }
        Ok(lue.paies.clone())
    }

    /// Ses paies validees de `m`, relues, sans ses versements (le compteur de conges).
    pub(crate) fn validees(&self, m: Mois) -> R<Vec<Paie>> {
        self.lue(m, |p| &p.validees)
    }

    /// Ce qui a ete verse au salarie en `m`. Sa fiche se verifie chez qui lit, a son jour.
    pub(crate) fn versees(&self, m: Mois) -> R<Vec<PaieAnterieure>> {
        self.lue(m, |p| &p.versees)
    }

    /// Ses paies validees de `m` qui se regularisent sur l'annee, et ses versements de rappels.
    pub(crate) fn regularisees(&self, m: Mois) -> R<Vec<Paie>> {
        self.lue(m, |p| &p.regularisees)
    }

    /// Ses paies validees d'intermittent de `m`, et les versements de rappels de ses contrats d'intermittent.
    pub(crate) fn intermittentes(&self, m: Mois) -> R<Vec<Paie>> {
        self.lue(m, |p| &p.intermittentes)
    }
}
