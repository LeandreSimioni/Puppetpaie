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

    /// LE PREMIER JOUR OU UN ENGAGEMENT DE LA COMPAGNIE NOMME LE SALARIE `cle`, saisi, valide ou importe, lu au stock
    /// (`stock::Stock::du_dossier`) ; aucun : `None`. D'ou part son anciennete quand sa fiche ne la dit pas
    /// (`calcul::DebutDeLAnciennete`) : le calcul ne recoit que ce jour, pas le stock.
    pub fn premier_engagement(&self, cle: &IdSalarie) -> R<Option<socle::date::Jour>> {
        Ok(crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.objets().iter().filter(|o| o.carte().salarie.as_ref() == Some(cle)).filter_map(|o| o.carte().debut).min())
    }

    /// LES MOIS SAISIS JUSQU'A `courant` (`stock::Stock::mois_saisis`) : ceux dont un panier peut lire le passe.
    pub(crate) fn mois_saisis(&self, courant: Mois) -> R<Vec<Mois>> {
        crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.mois_saisis(courant)
    }

    /// LE SALARIE `cle` (la cle de sa fiche) A-T-IL UN CONTRAT PAYE AU MOIS COMMENCE AVANT `mois` (`conges::mensuel_avant`) ?
    pub(crate) fn mensuel_avant(&self, cle: &IdSalarie, mois: Mois) -> R<bool> {
        crate::conges::mensuel_avant(&crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.objets(), mois, cle)
    }

    /// LE DEBUT DU SERVICE QUE COMPTE LA FIN DU CONTRAT DE LA CARTE `e`, de nature `nat` (`solde::debut_du_service`).
    pub(crate) fn debut_du_service(&self, e: &crate::saisie::Carte, nat: &droit::natures::Nature) -> R<socle::date::Jour> {
        crate::solde::debut_du_service(&crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.objets(), e, nat)
    }

    /// LE DEBUT DU CDI QUI POURSUIT A SON ISSUE LE CDD DE LA CARTE `e`, fini le `fin`, s'il en est un (`solde::cdi_a_l_issue`).
    pub(crate) fn cdi_a_l_issue(&self, e: &crate::saisie::Carte, fin: &socle::date::Jour) -> R<Option<socle::date::Jour>> {
        crate::solde::cdi_a_l_issue(&*crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?, e, fin)
    }

    /// LES CARTES VALIDES DU SALARIE `salarie` DANS L'ECRAN DE `mois`, sous la validation de la porte (`etats::cartes_validees`).
    pub(crate) fn cartes_validees(&self, mois: Mois, salarie: &IdSalarie) -> R<Vec<crate::saisie::Carte>> {
        crate::etats::cartes_validees(&*crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?, mois, salarie, &self.validation)
    }

    /// L'HISTORIQUE DES ENGAGEMENTS VALIDES DU SALARIE `salarie` JUSQU'A `jusqu_a`, mois par mois (`stock::Stock::mois_valides`).
    pub(crate) fn mois_valides(&self, salarie: &IdSalarie, jusqu_a: Mois) -> R<Arc<Vec<crate::stock::MoisValide>>> {
        crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.mois_valides(salarie, jusqu_a)
    }

    /// LES DEBUTS DES CONTRATS PAYES AU MOIS DU SALARIE `salarie` DONT LA PAIE DE `mois` EST ECRITE, sous la validation de
    /// la porte (`etats::debuts_des_paies_ecrites`).
    pub(crate) fn debuts_des_paies_ecrites(&self, mois: Mois, salarie: &IdSalarie) -> R<Vec<socle::date::Jour>> {
        crate::etats::debuts_des_paies_ecrites(&*crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?, &self.lu.racine, mois, salarie, &self.validation)
    }

    /// LES ENGAGEMENTS QUI TOUCHENT `mois`, tels qu'ecrits (`stock::Stock::du_mois`).
    pub(crate) fn du_mois(&self, mois: Mois) -> R<Vec<crate::stock::Objet>> {
        crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.du_mois(mois)
    }

    /// LA SAISIE DE `mois` QUE LE CALCUL DES ENGAGEMENTS DE RANGS `rangs` LIT (`etats::saisie_des_rangs`).
    pub(crate) fn saisie_des_rangs(&self, mois: Mois, rangs: &[crate::saisie::RangDansLeMois]) -> R<(crate::saisie::VueDuMois, BTreeMap<crate::saisie::RangDansLeMois, usize>, Vec<crate::stock::Objet>)> {
        crate::etats::saisie_des_rangs(&self.lu.racine, &*crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?, mois, rangs)
    }

    /// LE CONTRAT N° `numero` DU SALARIE `salarie`, s'il en est un (`stock::Stock::du_contrat`).
    pub(crate) fn du_contrat(&self, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> R<Option<crate::stock::Objet>> {
        Ok(crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.du_contrat(salarie, numero))
    }

    /// LA SAISIE `data` AVEC LES PAIES ECRITES DE SES CARTES VALIDES (`etats::avec_les_paies_ecrites`).
    pub(crate) fn avec_les_paies_ecrites(&self, data: &crate::saisie::VueDuMois) -> R<crate::saisie::VueDuMois> {
        crate::etats::avec_les_paies_ecrites(&self.lu, data)
    }

    /// LES RAPPELS DE SALAIRE DU MOIS `r` DU CONTRAT `o` VERSES ENTRE `r` ET `verse` (`etats::rappels_verses_avant`).
    pub(crate) fn rappels_verses_avant(&self, o: &crate::stock::Objet, porteur: bool, r: Mois, verse: Mois) -> R<Vec<crate::LignePaie>> {
        crate::etats::rappels_verses_avant(&self.lu, o, porteur, r, verse)
    }

    /// LES IMPREVUS DU SALARIE `cle` (la cle de sa fiche), tels que le magasin les range (`imprevus::du_salarie`).
    pub fn imprevus_du_salarie(&self, cle: &IdSalarie) -> R<Vec<Imprevu>> {
        crate::imprevus::du_salarie(&self.lu.racine, cle)
    }

    /// Les imprevus du salarie `fiche` (la cle de sa fiche, ou le refus de qui n'en a pas), lus une fois
    /// (`imprevus::lus_du_salarie`) : ceux que porte le panier d'une paie, et que recoit qui construit sa fiche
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
/// (`etats::passe_du_mois`, sa relecture faite une fois par geste), et son refus a lui.
pub(crate) fn panier<'c>(ctx: &Contexte, compagnie: &'c VariablesDeLaCompagnie, salarie: &IdSalarie, lus: BTreeSet<Mois>) -> VariablesDUnePaie<'c> {
    let passe = lus.into_iter().map(|m| (m, crate::etats::passe_du_mois(ctx, compagnie, m, salarie))).collect();
    let imprevus = compagnie.imprevus_lus(ctx.fiche_de(salarie).map(|f| f.id));
    let premier_engagement = compagnie.premier_engagement(salarie);
    VariablesDUnePaie { salarie: salarie.clone(), passe, apports: BTreeMap::new(), du_mois: &[], imprevus, premier_engagement }
}

/// LE PANIER D'UNE PAIE DE `mois` DU SALARIE `salarie` (la cle de sa fiche), REMPLI D'AVANCE de ce que chaque mois d'avant
/// de son annee (`mois_lus`) lui a apporte (`etats::apports_du_mois`) : les cumuls de l'annee le lisent, sans relire une
/// paie. Le passe d'aucun mois n'y est.
pub(crate) fn panier_de_l_annee<'c>(ctx: &Contexte, compagnie: &'c VariablesDeLaCompagnie, salarie: &IdSalarie, mois: Mois) -> VariablesDUnePaie<'c> {
    let apports = mois_lus(mois).into_iter().map(|m| (m, crate::etats::apports_du_mois(ctx, compagnie, m, salarie))).collect();
    let imprevus = compagnie.imprevus_lus(ctx.fiche_de(salarie).map(|f| f.id));
    let premier_engagement = compagnie.premier_engagement(salarie);
    VariablesDUnePaie { salarie: salarie.clone(), passe: BTreeMap::new(), apports, du_mois: &[], imprevus, premier_engagement }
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
    /// Ce que chaque mois d'avant de l'annee lui a apporte (`panier_de_l_annee`).
    apports: BTreeMap<Mois, R<Arc<crate::annee::ApportsDUnMois>>>,
    /// Les paies des cartes validees du mois qui precedent la paie, dans l'ordre de la saisie (`engagement::charger_donnees`),
    /// puis les periodes de son mois deja calculees (`calcul::calculer_du_mois`) ; aucune pour qui ne calcule pas une paie.
    du_mois: &'c [Paie],
    /// Les imprevus du salarie (la cle de sa fiche).
    imprevus: crate::imprevus::ImprevusLus,
    /// Le premier jour ou un engagement de la compagnie le nomme (`VariablesDeLaCompagnie::premier_engagement`), ou son
    /// refus : d'ou part son anciennete quand sa fiche ne la dit pas.
    premier_engagement: R<Option<socle::date::Jour>>,
}

/// CE QUE LE SALARIE A RECU UN MOIS D'AVANT, tel que les calculs le lisent, rempli d'avance (`etats::passe_du_mois`) :
/// ses paies validees, relues ; ce qui lui a ete verse (ses paies validees, puis celles reprises d'un ancien logiciel
/// qu'aucune d'elles ne paie aussi). Chaque lecture garde son refus a elle. Chaque paie validee relue s'y garde a son
/// rang (`relues`) : la derniere paie d'un contrat fini, base de son versement de rappels, s'y prend
/// (`etats::derniere_paie`). Les cumuls de l'annee ne le lisent pas : ils lisent ce que chaque mois a apporte
/// (`annee::ApportsDUnMois`).
pub struct PasseDUnMois {
    pub(crate) validees: R<Vec<Paie>>,
    pub(crate) versees: R<Vec<PaieAnterieure>>,
    pub(crate) relues: BTreeMap<crate::saisie::RangDansLeMois, R<Paie>>,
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

    /// LES IMPREVUS DU SALARIE (`imprevus::ImprevusLus`).
    pub(crate) fn imprevus(&self) -> &crate::imprevus::ImprevusLus {
        &self.imprevus
    }

    /// Le premier jour ou un engagement de la compagnie nomme le salarie (`premier_engagement`), ou son refus.
    pub(crate) fn premier_engagement(&self) -> R<Option<socle::date::Jour>> {
        self.premier_engagement.clone()
    }

    /// Les mois dont le panier porte le passe, du plus ancien au plus recent : ceux qu'il a ete rempli pour lire.
    pub(crate) fn mois_du_passe(&self) -> impl Iterator<Item = Mois> + '_ {
        self.passe.keys().copied()
    }

    /// LA LECTURE `vue` DU PASSE DE `m`.
    fn lue<T: Clone>(&self, m: Mois, vue: impl Fn(&PasseDUnMois) -> &R<Vec<T>>) -> R<Vec<T>> {
        let passe = self.passe.get(&m).ok_or_else(|| {
            socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!("Défaut du logiciel : le calcul lit les paies de {} que son panier n'a pas : le signaler au développeur.", m.libelle(socle::mois::Graphie::Accentuee)),
            )
        })?;
        vue(passe.as_ref().map_err(Clone::clone)?).clone()
    }

    /// Ses paies validees de `m`, relues, sans ses versements (le compteur de conges).
    pub(crate) fn validees(&self, m: Mois) -> R<Vec<Paie>> {
        self.lue(m, |p| &p.validees)
    }

    /// Ce qui a ete verse au salarie en `m`. Sa fiche se verifie chez qui lit, a son jour.
    pub(crate) fn versees(&self, m: Mois) -> R<Vec<PaieAnterieure>> {
        self.lue(m, |p| &p.versees)
    }

    /// LA LECTURE `vue` DE CE QUE `m` A APPORTE A L'ANNEE.
    fn apportee<T: Clone>(&self, m: Mois, vue: impl Fn(&crate::annee::ApportsDUnMois) -> &R<Vec<T>>) -> R<Vec<T>> {
        let apports = self.apports.get(&m).ok_or_else(|| {
            socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!("Défaut du logiciel : le calcul lit ce que {} a apporté à l'année, que son panier n'a pas : le signaler au développeur.", m.libelle(socle::mois::Graphie::Accentuee)),
            )
        })?;
        vue(apports.as_ref().map_err(Clone::clone)?).clone()
    }

    /// Ce qui lui a ete verse en `m`, tel que les cumuls de l'annee le lisent : l'apport de chaque paie validee, puis
    /// chaque paie reprise qu'elles ne paient pas.
    pub(crate) fn versees_dans_l_annee(&self, m: Mois) -> R<Vec<crate::annee::VerseeDansLAnnee>> {
        self.apportee(m, |a| &a.versees)
    }

    /// Ce que ses paies de `m` qui se regularisent, et ses versements de rappels, ajoutent a la masse du plafond.
    pub(crate) fn masse_du_plafond(&self, m: Mois) -> R<Vec<droit::plafond::AnneeAnterieure>> {
        self.apportee(m, |a| &a.regularisees)
    }

    /// Ce que ses paies et versements de contrats d'intermittent de `m` ajoutent a l'annee de sa retraite complementaire.
    pub(crate) fn masse_de_la_retraite(&self, m: Mois) -> R<Vec<droit::plafond::AnneeAnterieure>> {
        self.apportee(m, |a| &a.intermittentes)
    }
}
