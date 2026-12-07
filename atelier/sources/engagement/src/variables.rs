//! LA PORTE PAR OU UN CALCUL LIT LE PASSE DE SON SALARIE (`VariablesDUnePaie`) : ce qui lui a ete verse les mois d'avant,
//! ses paies validees qui se regularisent et celles d'intermittent. Elle ne lit rien d'avance : chaque lecture se fait la
//! premiere fois que le calcul la demande, par la seule lecture d'un mois d'avant (`etats::verse_au_salarie`, une fois
//! par geste). Ce que le calcul ne demande pas ne se lit pas, et ce qui ne se lit pas ne refuse que le calcul qui s'en sert.
//! ET LA PORTE PAR OU IL LIT CE QUE SA COMPAGNIE A ECRIT (`VariablesDeLaCompagnie`) : son catalogue des rubriques et ses
//! copies, ses metiers crees, sur le meme principe, partagee par toutes les paies d'un mois.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use droit::catalogue::{Catalogues, CodeDeRubrique, Regles, Rubrique};
use droit::contexte::{Contexte, IdSalarie};
use droit::emplois::{CodeEmploi, Metier, MetierCree};
use socle::date::Jour;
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

/// CE QU'UN CALCUL LIT DE CE QUE SA COMPAGNIE A ECRIT, par sa seule porte (`variables_de_la_compagnie`), partage par
/// toutes les paies d'un mois : son catalogue des rubriques a chaque epoque et ses copies (`droit::catalogue::Catalogues`),
/// ses metiers crees. Chaque feuille se lit la premiere fois qu'un calcul la demande, une seule fois (au registre du
/// calcul suivi, ou elle se note) ; ce que le calcul ne demande pas ne se lit pas, et un refus ne ferme que le calcul qui
/// s'en sert.
pub struct VariablesDeLaCompagnie<'c> {
    racine: &'c Path,
    rubriques: OnceLock<R<Arc<Catalogues>>>,
    metiers_crees: OnceLock<R<Arc<Vec<MetierCree>>>>,
}

/// LA PORTE DE CE QUE LA COMPAGNIE DE `ctx` A ECRIT : elle ne lit rien, et ne refuse rien.
pub(crate) fn variables_de_la_compagnie(ctx: &Contexte) -> VariablesDeLaCompagnie<'_> {
    VariablesDeLaCompagnie { racine: &ctx.racine, rubriques: OnceLock::new(), metiers_crees: OnceLock::new() }
}

impl VariablesDeLaCompagnie<'_> {
    /// Le catalogue des rubriques de la compagnie, toutes ses epoques (`droit::catalogue::catalogues`).
    fn catalogues(&self) -> R<Arc<Catalogues>> {
        self.rubriques.get_or_init(|| droit::catalogue::catalogues(self.racine)).clone()
    }

    /// La rubrique `code` telle qu'elle vaut a `jour` ; un code que le catalogue n'a pas se refuse.
    pub(crate) fn rubrique(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Rubrique> {
        self.catalogues()?.rubrique(code, jour)
    }

    /// Les regles de ses rubriques : ses copies (`Regles`).
    pub(crate) fn regles(&self) -> R<Regles> {
        Ok(self.catalogues()?.regles())
    }

    /// LE METIER `code` QU'UNE CARTE A CHOISI (`CodeEmploi::metier_tel_que_choisi`) : `choisie`, la ligne du metier cree
    /// qu'elle porte ; ses metiers crees ne se lisent que pour un code cree qu'elle ne porte pas.
    pub(crate) fn metier(&self, code: &CodeEmploi, choisie: Option<&MetierCree>) -> R<Metier> {
        code.metier_tel_que_choisi(choisie, || self.metiers_crees.get_or_init(|| droit::emplois::metiers_crees_notes(self.racine)).clone())
    }
}
