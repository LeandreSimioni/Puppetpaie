//! LA PORTE PAR OU LE CALCUL D'UNE PAIE LIT SON SALARIE (`VariablesDUnePaie`) : ses paies des mois d'avant, les
//! engagements qui le nomment, ses imprevus. Elle ne lit rien d'avance : chaque lecture se fait la premiere fois que le
//! calcul la demande, par le lecteur que tout le logiciel prend (`etats::verse_au_salarie` pour un mois d'avant, lu une
//! fois par geste ; `stock::objets` et `imprevus::du_salarie`, lus une fois par geste par `socle::forme`). Ce que le
//! calcul ne demande pas ne se lit pas, et ce qui ne se lit pas ne refuse que le calcul qui s'en sert.

use droit::contexte::{Contexte, IdSalarie};
use socle::echec::R;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::PaieAnterieure;
use crate::imprevus::Imprevu;
use crate::stock::Objet;
use crate::Engagement;

/// CE QUE LA PAIE D'UN ENGAGEMENT LIT DE SON SALARIE, par sa seule porte (`variables_de_la_paie`) : pour un mois de
/// l'annee avant le sien, ce qui lui a ete verse, ses paies validees qui se regularisent et celles d'intermittent
/// (`etats::verse_au_salarie`, le mois lu a son propre contexte) ; les engagements qui le nomment ; ses imprevus.
pub struct VariablesDUnePaie<'c> {
    ctx: &'c Contexte,
    /// Le salarie, tel que l'engagement le nomme : la cle de sa fiche.
    salarie: IdSalarie,
}

/// LA PORTE DES VARIABLES DE LA PAIE DE L'ENGAGEMENT `eng` : elle ne lit rien, et ne refuse rien.
pub(crate) fn variables_de_la_paie<'c>(ctx: &'c Contexte, eng: &Engagement) -> VariablesDUnePaie<'c> {
    VariablesDUnePaie { ctx, salarie: eng.salarie.clone() }
}

impl VariablesDUnePaie<'_> {
    /// Ce qui a ete verse au salarie en `m` (`etats::paies_du_salarie`).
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

    /// Les engagements de la compagnie qui le nomment, du plus ancien au plus recent (`stock::objets`).
    pub(crate) fn historique(&self) -> R<Vec<Objet>> {
        Ok(crate::stock::objets(&self.ctx.racine)?.into_iter().filter(|o| o.carte().salarie.as_ref() == Some(&self.salarie)).collect())
    }

    /// Ses imprevus, dans l'ordre du magasin (`imprevus::du_salarie`).
    pub(crate) fn imprevus(&self) -> R<Vec<Imprevu>> {
        crate::imprevus::du_salarie(&self.ctx.racine, &self.salarie)
    }
}
