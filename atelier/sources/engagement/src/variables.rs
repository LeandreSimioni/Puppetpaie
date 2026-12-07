//! LA PORTE PAR OU UN CALCUL LIT LE PASSE DE SON SALARIE (`VariablesDUnePaie`) : ce qui lui a ete verse les mois d'avant,
//! ses paies validees qui se regularisent et celles d'intermittent. Elle ne lit rien d'avance : chaque lecture se fait la
//! premiere fois que le calcul la demande, par la seule lecture d'un mois d'avant (`etats::verse_au_salarie`, une fois
//! par geste). Ce que le calcul ne demande pas ne se lit pas, et ce qui ne se lit pas ne refuse que le calcul qui s'en sert.

use droit::contexte::{Contexte, IdSalarie};
use socle::echec::R;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::PaieAnterieure;

/// CE QU'UN CALCUL LIT DU PASSE DE SON SALARIE, par sa seule porte (`variables_de_la_paie`) : pour un mois de l'annee
/// avant le sien, ce qui lui a ete verse, ses paies validees qui se regularisent et celles d'intermittent
/// (`etats::verse_au_salarie`, le mois lu a son propre contexte).
pub struct VariablesDUnePaie<'c> {
    ctx: &'c Contexte,
    /// Le salarie : la cle de sa fiche.
    salarie: IdSalarie,
}

/// LA PORTE DU PASSE DU SALARIE `salarie` (la cle de sa fiche) : elle ne lit rien, et ne refuse rien.
pub(crate) fn variables_de_la_paie<'c>(ctx: &'c Contexte, salarie: &IdSalarie) -> VariablesDUnePaie<'c> {
    VariablesDUnePaie { ctx, salarie: salarie.clone() }
}

impl VariablesDUnePaie<'_> {
    /// Le salarie dont elle lit le passe.
    pub(crate) fn salarie(&self) -> &IdSalarie {
        &self.salarie
    }

    /// Ce qui a ete verse au salarie en `m` (`etats::paies_du_salarie`). Sa fiche se verifie chez qui lit, a son jour.
    pub(crate) fn versees(&self, m: Mois) -> R<Vec<PaieAnterieure>> {
        crate::etats::paies_du_salarie(self.ctx, m, &self.salarie)
    }

    /// Ses paies validees de `m` qui se regularisent sur l'annee (`etats::paies_validees_regularisees`).
    pub(crate) fn regularisees(&self, m: Mois) -> R<Vec<Paie>> {
        crate::etats::paies_validees_regularisees(self.ctx, m, &self.salarie)
    }

    /// Ses paies validees d'intermittent de `m` (`etats::paies_validees_intermittentes`).
    pub(crate) fn intermittentes(&self, m: Mois) -> R<Vec<Paie>> {
        crate::etats::paies_validees_intermittentes(self.ctx, m, &self.salarie)
    }
}
