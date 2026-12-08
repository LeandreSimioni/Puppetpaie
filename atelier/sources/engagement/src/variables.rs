//! LES PORTES PAR OU UN CALCUL LIT CE QUE SA COMPAGNIE A ECRIT HORS DE SES FICHES ET DE SES ENGAGEMENTS (ses versements
//! de rappels, ses pieces importees, ses imprevus : `VariablesDeLaCompagnie`), ouverte a l'entree d'un geste
//! ou d'une lecture et recue de son appelant par tout ce que ce calcul traverse, ET LE PASSE DE SON SALARIE
//! (`VariablesDUnePaie`), qui ne lit rien d'avance : chaque lecture se fait la premiere fois que le calcul la demande
//! (`etats::verse_au_salarie`, une fois par geste), et ce qui ne se lit pas ne refuse que le calcul qui s'en sert.

use std::sync::Arc;

use droit::contexte::{Contexte, IdSalarie, LuDeLaCompagnie};
use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::PaieAnterieure;
use crate::imprevus::Imprevu;

/// CE QU'UN CALCUL LIT DE CE QUE SA COMPAGNIE A ECRIT HORS DE SES FICHES, par sa seule porte
/// (`variables_de_la_compagnie`) : ses versements de rappels (`paies`), ses pieces importees (`importe`) et ses imprevus
/// (`imprevus`), lus par leur lecteur a chaque demande. Ses engagements et la saisie de ses mois, le calcul les lit au
/// stock (`stock::Stock::du_dossier`) ; son catalogue des rubriques et ses metiers crees, au `Contexte`
/// (`droit::contexte::LuDeLaCompagnie`).
/// Elle est une valeur, et non un emprunt : une lecture que le geste garde (`etats::VerseAuMois`) garde la copie de la
/// porte du geste qui l'a ouverte.
#[derive(Clone)]
pub struct VariablesDeLaCompagnie {
    lu: Arc<LuDeLaCompagnie>,
}

/// LA PORTE DE CE QUE LA COMPAGNIE LUE `lu` A ECRIT, a l'entree d'un geste ou d'une lecture : elle ne lit rien, et ne
/// refuse rien.
pub fn variables_de_la_compagnie(lu: &Arc<LuDeLaCompagnie>) -> VariablesDeLaCompagnie {
    VariablesDeLaCompagnie { lu: lu.clone() }
}

impl VariablesDeLaCompagnie {
    /// Son dossier, ou ses paies s'ecrivent (`paies`).
    pub(crate) fn racine(&self) -> &std::path::Path {
        &self.lu.racine
    }

    /// Ce que le mur a lu de sa compagnie : ses pieces importees se lisent par lui (`importe`), et son stock
    /// (`Stock::du_dossier`) avec son catalogue des rubriques.
    pub(crate) fn lu(&self) -> &LuDeLaCompagnie {
        &self.lu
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

    /// LA PORTE DU PASSE DU SALARIE `salarie` (la cle de sa fiche), dans cette compagnie : elle ne lit rien, et ne refuse
    /// rien.
    pub fn de_la_paie<'c>(&'c self, ctx: &'c Contexte, salarie: &IdSalarie) -> VariablesDUnePaie<'c> {
        VariablesDUnePaie { ctx, compagnie: self, salarie: salarie.clone() }
    }
}

/// CE QU'UN CALCUL LIT DU PASSE DE SON SALARIE, par sa seule porte (`VariablesDeLaCompagnie::de_la_paie`) : pour un mois
/// de l'annee avant le sien, ce qui lui a ete verse, ses paies validees qui se regularisent et celles d'intermittent
/// (`etats::verse_au_salarie`, le mois lu a son propre contexte) ; le taux de prelevement a la source recu pour lui
/// (`taux_de_pas`), qui n'est pas son passe mais ce que la DGFiP a transmis ; et ce que sa compagnie a ecrit
/// (`compagnie`).
pub struct VariablesDUnePaie<'c> {
    ctx: &'c Contexte,
    compagnie: &'c VariablesDeLaCompagnie,
    /// Le salarie : la cle de sa fiche.
    salarie: IdSalarie,
}

impl<'c> VariablesDUnePaie<'c> {
    /// Ce que sa compagnie a ecrit.
    pub(crate) fn compagnie(&self) -> &'c VariablesDeLaCompagnie {
        self.compagnie
    }

    /// Le salarie dont elle lit le passe.
    pub(crate) fn salarie(&self) -> &IdSalarie {
        &self.salarie
    }

    /// Ce qui a ete verse au salarie en `m` (`etats::paies_du_salarie`). Sa fiche se verifie chez qui lit, a son jour.
    pub(crate) fn versees(&self, m: Mois) -> R<Vec<PaieAnterieure>> {
        crate::etats::paies_du_salarie(self.ctx, self.compagnie, m, &self.salarie)
    }

    /// Ses paies validees de `m` qui se regularisent sur l'annee (`etats::paies_validees_regularisees`).
    pub(crate) fn regularisees(&self, m: Mois) -> R<Vec<Paie>> {
        crate::etats::paies_validees_regularisees(self.ctx, self.compagnie, m, &self.salarie)
    }

    /// Le taux de prelevement a la source recu pour lui qui s'applique a un versement du jour `le` de la paie du mois
    /// `mois`, ou `None` : la grille (`droit::pas::taux_dgfip`, qui note sa lecture).
    pub(crate) fn taux_de_pas(&self, le: Jour, mois: Mois) -> R<Option<droit::pas::TauxRecu>> {
        droit::pas::taux_dgfip(self.ctx, &self.salarie, Some(le), Some(mois))
    }

    /// Ses paies validees d'intermittent de `m` (`etats::paies_validees_intermittentes`).
    pub(crate) fn intermittentes(&self, m: Mois) -> R<Vec<Paie>> {
        crate::etats::paies_validees_intermittentes(self.ctx, self.compagnie, m, &self.salarie)
    }
}
