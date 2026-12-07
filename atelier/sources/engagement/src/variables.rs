//! LES PORTES PAR OU UN CALCUL LIT CE QUE SA COMPAGNIE A ECRIT (`VariablesDeLaCompagnie`), ouverte a l'entree d'un geste
//! ou d'une lecture et recue de son appelant par tout ce que ce calcul traverse, ET LE PASSE DE SON SALARIE
//! (`VariablesDUnePaie`), qui ne lit rien d'avance : chaque lecture se fait la premiere fois que le calcul la demande
//! (`etats::verse_au_salarie`, une fois par geste), et ce qui ne se lit pas ne refuse que le calcul qui s'en sert.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use droit::catalogue::{Catalogues, CodeDeRubrique, Regles, Rubrique};
use droit::contexte::{Contexte, IdSalarie};
use droit::emplois::{CodeEmploi, Metier, MetierCree};
use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;

use crate::calcul::Paie;
use crate::etats::PaieAnterieure;
use crate::imprevus::Imprevu;
use crate::stock::Objet;

/// CE QU'UN CALCUL LIT DE CE QUE SA COMPAGNIE A ECRIT, par sa seule porte (`variables_de_la_compagnie`) : son catalogue
/// des rubriques a chaque epoque (`droit::catalogue::Catalogues`), tel que la garde du geste le rend
/// (`droit::catalogue::catalogues`, une demande par porte), ses copies (`Regles`), de la meme lecture, et ses metiers
/// crees, que leur garde du geste rend a chaque demande ; ses engagements et la saisie de ses mois (`stock`), ses
/// versements de rappels (`paies`), ses pieces importees (`importe`) et ses imprevus (`imprevus`), lus par leur lecteur a
/// chaque demande. Le catalogue demande a un jour note sa feuille au registre du
/// calcul suivi ouvert a ce moment : une porte partagee par les paies d'un mois suppose un registre pour tout le mois (`etats::calculer_les_rangs`).
/// Un catalogue qui ne se lit pas ne refuse que le calcul qui demande une rubrique. Elle est une valeur, et non un
/// emprunt : une lecture que le geste garde (`etats::VerseAuMois`) garde la copie de la porte du geste qui l'a ouverte.
#[derive(Clone)]
pub struct VariablesDeLaCompagnie {
    racine: PathBuf,
    catalogues: R<Arc<Catalogues>>,
}

/// LA PORTE DE CE QUE LA COMPAGNIE DE `racine` A ECRIT, a l'entree d'un geste ou d'une lecture : elle demande le
/// catalogue des rubriques a sa garde, et ne refuse rien. Elle garde le catalogue qu'elle a recu : l'ecriture des
/// rubriques (`routes::rubriques`) rend la porte qu'elle ouvre apres elle.
pub fn variables_de_la_compagnie(racine: &Path) -> VariablesDeLaCompagnie {
    VariablesDeLaCompagnie { racine: racine.to_path_buf(), catalogues: droit::catalogue::catalogues(racine) }
}

impl VariablesDeLaCompagnie {
    /// Le dossier de la compagnie : la comparaison d'une paie importee y lit son propre contexte (`ecarts::refaire`).
    pub(crate) fn racine(&self) -> &Path {
        &self.racine
    }

    /// SON CATALOGUE DES RUBRIQUES, toutes ses epoques, tel que la porte l'a recu : le seul chemin de ce qui suit ; son
    /// refus ne ferme que qui le lit.
    pub fn catalogues(&self) -> R<&Catalogues> {
        self.catalogues.as_deref().map_err(Clone::clone)
    }

    /// La rubrique `code` telle qu'elle vaut a `jour` ; un code que le catalogue n'a pas se refuse.
    pub fn rubrique(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Rubrique> {
        self.catalogues()?.rubrique(code, jour)
    }

    /// La rubrique `code` telle qu'elle vaut a `jour`, `None` si le catalogue ne l'a pas.
    pub fn rubrique_du_code(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Option<Rubrique>> {
        self.catalogues()?.rubrique_du_code(code, jour)
    }

    /// UNE RUBRIQUE QU'UNE CARTE SAISIT, telle qu'elle vaut a `jour` (`Catalogues::rubrique_a_saisir`).
    pub fn rubrique_a_saisir(&self, code: &CodeDeRubrique, jour: &Jour) -> R<Rubrique> {
        self.catalogues()?.rubrique_a_saisir(code, jour)
    }

    /// Le catalogue des rubriques a `jour`.
    pub fn catalogue(&self, jour: &Jour) -> R<Arc<Vec<Rubrique>>> {
        self.catalogues()?.au(jour)
    }

    /// Les regles de ses rubriques : ses copies, de la meme lecture que son catalogue (`Catalogues::regles`).
    pub fn regles(&self) -> R<Regles> {
        Ok(self.catalogues()?.regles())
    }

    /// LE METIER `code` QU'UNE CARTE A CHOISI (`CodeEmploi::metier_tel_que_choisi`) : `choisie`, la ligne du metier cree
    /// qu'elle porte ; ses metiers crees ne se lisent que pour un code cree qu'elle ne porte pas.
    pub fn metier(&self, code: &CodeEmploi, choisie: Option<&MetierCree>) -> R<Metier> {
        code.metier_tel_que_choisi(choisie, &self.racine)
    }

    /// LE JOUR DE L'HORLOGE, au moment ou le calcul le demande (`droit::contexte::aujourdhui`, qui note sa lecture) :
    /// l'age d'un salarie (`solde::age`). Il ne vient pas de ce que la compagnie a ecrit et n'emploie rien de la porte ;
    /// il est une methode d'elle pour que le calcul ne lise l'horloge que par la porte qu'il a recue. Le mois du present
    /// se lit, lui, au jour de son `Contexte` (`etats::mois_present`), qu'une horloge de compagnie fictive pose au jour
    /// qu'elle joue.
    pub fn aujourdhui(&self) -> R<Jour> {
        droit::contexte::aujourdhui()
    }

    /// SES ENGAGEMENTS, du plus ancien au plus recent (`stock::objets`).
    pub fn objets(&self) -> R<Vec<Objet>> {
        crate::stock::objets(&self.racine)
    }

    /// LES MOIS QUE SA SAISIE A TOUCHES (`stock::mois_saisis`).
    pub fn mois_saisis(&self) -> R<Vec<Mois>> {
        crate::stock::mois_saisis(&self.racine)
    }

    /// LES ENGAGEMENTS QUE L'ECRAN DE `mois` MONTRE, dans son ordre (`stock::objets_du_mois`).
    pub(crate) fn objets_du_mois(&self, mois: Mois) -> R<Vec<Objet>> {
        crate::stock::objets_du_mois(&self.racine, mois)
    }

    /// LA SAISIE DU MOIS `mois`, s'il en a une (`stock::vue_du_mois`).
    pub(crate) fn vue_du_mois(&self, mois: Mois) -> R<Option<crate::saisie::VueDuMois>> {
        crate::stock::vue_du_mois(&self.racine, mois)
    }

    /// L'ENGAGEMENT DU CONTRAT `numero` DU SALARIE `salarie`, ou qu'il soit ecrit (`stock::du_contrat`).
    pub(crate) fn du_contrat(&self, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> R<Option<Objet>> {
        crate::stock::du_contrat(&self.racine, salarie, numero)
    }

    /// LES VERSEMENTS DE RAPPELS DE `mois`, chacun avec son salarie et son contrat (`paies::versements_du_mois`).
    pub(crate) fn versements_du_mois(&self, mois: Mois) -> R<Vec<(IdSalarie, crate::numeros::NumeroContrat, crate::rappel::Versement)>> {
        crate::paies::versements_du_mois(&self.racine, mois)
    }

    /// LES PAIES DU SALARIE `salarie` DE `mois` REPRISES D'UN ANCIEN LOGICIEL (`importe::reprises_du_salarie`).
    pub(crate) fn reprises_du_salarie(&self, mois: Mois, salarie: &IdSalarie) -> R<Vec<crate::importe::PaieReprise>> {
        crate::importe::reprises_du_salarie(&self.racine, mois, salarie)
    }

    /// L'HISTORIQUE DES ENGAGEMENTS VALIDES DU SALARIE `salarie` jusqu'au mois `jusqu_a`, mois par mois
    /// (`stock::mois_valides`).
    pub(crate) fn mois_valides(&self, salarie: &IdSalarie, jusqu_a: Mois) -> R<Arc<Vec<crate::stock::MoisValide>>> {
        crate::stock::mois_valides(&self.racine, salarie, jusqu_a)
    }

    /// LA SAISIE DU MOIS `mois` ET SON EMPREINTE, s'il en a une (`stock::vue_et_empreinte`).
    pub(crate) fn vue_et_empreinte(&self, mois: Mois) -> R<Option<Arc<(crate::saisie::VueDuMois, socle::fichiers::EmpreinteDeSaisie)>>> {
        crate::stock::vue_et_empreinte(&self.racine, mois)
    }

    /// L'ENGAGEMENT IMPORTE QUE LA CARTE `carte` CONTINUE ICI, s'il en est un (`importe::continue_par`).
    pub fn importe_que_continue(&self, carte: &crate::saisie::Carte) -> R<Option<crate::importe::Importe>> {
        crate::importe::continue_par(&self.racine, carte)
    }

    /// LES IMPREVUS DU SALARIE `cle` (la cle de sa fiche), tels que le magasin les range (`imprevus::du_salarie`, qui
    /// note leur lecture).
    pub fn imprevus_du_salarie(&self, cle: &IdSalarie) -> R<Vec<Imprevu>> {
        crate::imprevus::du_salarie(&self.racine, cle)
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
