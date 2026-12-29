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
use crate::affiches::Question;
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
    /// Le carnet ou elle note chaque question qu'on lui pose et sa reponse, pendant le calcul d'une carte en saisie
    /// dont l'affiche se fait (`affiches`) ; aucun ailleurs.
    carnet: Option<crate::affiches::Carnet>,
}

/// LA PORTE DE CE QUE LA COMPAGNIE LUE `lu` A ECRIT, a l'entree d'un geste ou d'une lecture : elle ne lit rien, et ne
/// refuse rien ; aucune validation n'y est en cours.
pub fn variables_de_la_compagnie(lu: &Arc<LuDeLaCompagnie>) -> VariablesDeLaCompagnie {
    VariablesDeLaCompagnie { lu: lu.clone(), validation: EnValidation::aucune(), carnet: None }
}

impl VariablesDeLaCompagnie {
    /// La validation sous laquelle le calcul se fait (`EnValidation::aucune` hors d'une validation).
    pub(crate) fn validation(&self) -> &EnValidation {
        &self.validation
    }

    /// La meme porte, le calcul se faisant sous la validation `validation` ; elle note dans le meme carnet.
    pub(crate) fn sous(&self, validation: EnValidation) -> VariablesDeLaCompagnie {
        VariablesDeLaCompagnie { lu: self.lu.clone(), validation, carnet: self.carnet.clone() }
    }

    /// La meme porte, qui note chaque question et sa reponse dans un carnet neuf, rendu avec elle.
    #[cfg(feature = "saisie")]
    pub(crate) fn notant(&self) -> (VariablesDeLaCompagnie, crate::affiches::Carnet) {
        let carnet = crate::affiches::Carnet::neuf();
        (VariablesDeLaCompagnie { lu: self.lu.clone(), validation: self.validation.clone(), carnet: Some(carnet.clone()) }, carnet)
    }

    /// La reponse `lire` a la question `question`, notee au carnet s'il y en a un.
    pub(crate) fn noter<T: std::fmt::Debug>(&self, question: impl FnOnce() -> crate::affiches::Question, lire: impl FnOnce() -> R<T>) -> R<T> {
        let reponse = lire();
        if let Some(c) = &self.carnet {
            c.noter(Some(question()), &reponse, &self.validation);
        }
        reponse
    }

    /// La reponse `lire` a la question `question` ; une question qui ne se pose pas de nouveau (`None`) rend le carnet
    /// sans affiche.
    fn noter_si<T: std::fmt::Debug>(&self, question: Option<crate::affiches::Question>, lire: impl FnOnce() -> R<T>) -> R<T> {
        let reponse = lire();
        if let Some(c) = &self.carnet {
            c.noter(question, &reponse, &self.validation);
        }
        reponse
    }

    /// L'EMPREINTE DE LA REPONSE QUE LA COMPAGNIE DONNE AUJOURD'HUI a la question `question`, posee au contexte `ctx` :
    /// ce qu'une affiche compare a la reponse notee quand elle s'est faite (`affiches::Etiquette`). Rien ne se note.
    #[cfg(feature = "saisie")]
    pub(crate) fn reponse_a(&self, ctx: &Contexte, question: &crate::affiches::Question) -> socle::fichiers::Empreinte {
        use crate::affiches::{empreinte_de, Question as Q};
        let porte = VariablesDeLaCompagnie { lu: self.lu.clone(), validation: EnValidation::aucune(), carnet: None };
        match question {
            Q::VersementsDuMois { mois } => empreinte_de(&porte.versements_du_mois(*mois)),
            Q::ReprisesDuSalarie { mois, salarie } => empreinte_de(&porte.reprises_du_salarie(*mois, salarie)),
            Q::ImporteQueContinue { carte } => empreinte_de(&porte.importe_que_continue(carte)),
            Q::PremierEngagement { salarie } => empreinte_de(&porte.premier_engagement(salarie)),
            Q::MoisSaisis { courant } => empreinte_de(&porte.mois_saisis(*courant)),
            Q::ContratDeLaReprise { carte, date } => empreinte_de(&porte.contrat_de_la_reprise(carte, date)),
            Q::CddPoursuivi { carte } => empreinte_de(&porte.cdd_poursuivi(carte)),
            Q::JoursDePresenceAvant { carte } => empreinte_de(&porte.jours_de_presence_avant(carte)),
            Q::CdiALIssue { carte, fin } => empreinte_de(&porte.cdi_a_l_issue(carte, fin)),
            Q::CartesValidees { mois, salarie } => empreinte_de(&porte.cartes_validees(*mois, salarie)),
            Q::MoisValides { salarie, jusqu_a } => empreinte_de(&porte.mois_valides(salarie, *jusqu_a)),
            Q::DuMois { mois } => empreinte_de(&porte.du_mois(*mois)),
            Q::EnSaisieAvant { mois, place } => empreinte_de(&porte.en_saisie_avant(*mois, *place)),
            Q::SaisieDesRangs { mois, rangs } => empreinte_de(&porte.saisie_des_rangs(*mois, rangs)),
            Q::DuContrat { salarie, numero } => empreinte_de(&porte.du_contrat(salarie, numero)),
            Q::AvecLesPaiesEcrites { data, places } => {
                let mut data = data.clone();
                for (c, p) in data.engagements.iter_mut().zip(places) {
                    c.place = *p;
                }
                empreinte_de(&porte.avec_les_paies_ecrites(&data))
            }
            Q::PagesEcrites { salarie, numero } => match porte.du_contrat(salarie, numero) {
                Ok(Some(o)) => empreinte_de(&porte.pages_ecrites(&o)),
                // Le contrat n'est plus : la reponse n'est plus celle qui a ete notee.
                autre => empreinte_de(&autre),
            },
            Q::RappelsVersesAvant { salarie, numero, porteur, r, verse } => match porte.du_contrat(salarie, numero) {
                Ok(Some(o)) => empreinte_de(&porte.rappels_verses_avant(&o, *porteur, *r, *verse)),
                // Le contrat n'est plus : la reponse n'est plus celle qui a ete notee.
                autre => empreinte_de(&autre),
            },
            Q::ImprevusDuSalarie { salarie } => empreinte_de(&porte.imprevus_du_salarie(salarie)),
            Q::ImprevusLus { salarie } => empreinte_de(&crate::imprevus::lus_du_salarie(&porte.lu.racine, salarie)),
            Q::PasseDuMois { mois, salarie } => empreinte_de(&crate::etats::passe_du_mois(ctx, &porte, *mois, salarie)),
            Q::ApportsDuMois { mois, salarie } => empreinte_de(&crate::etats::apports_du_mois(ctx, &porte, *mois, salarie)),
        }
    }

    /// LES VERSEMENTS DE RAPPELS DE `mois`, chacun avec son salarie et son contrat (`paies::versements_du_mois`).
    pub(crate) fn versements_du_mois(&self, mois: Mois) -> R<Vec<(IdSalarie, crate::numeros::NumeroContrat, crate::rappel::Versement)>> {
        self.noter(|| Question::VersementsDuMois { mois }, || crate::paies::versements_du_mois(&self.lu.racine, mois))
    }

    /// LES PAIES DU SALARIE `salarie` DE `mois` REPRISES D'UN ANCIEN LOGICIEL (`importe::reprises_du_salarie`).
    pub(crate) fn reprises_du_salarie(&self, mois: Mois, salarie: &IdSalarie) -> R<Vec<crate::importe::PaieReprise>> {
        self.noter(|| Question::ReprisesDuSalarie { mois, salarie: salarie.clone() }, || crate::importe::reprises_du_salarie(&self.lu, mois, salarie))
    }

    /// L'ENGAGEMENT IMPORTE QUE LA CARTE `carte` CONTINUE ICI, s'il en est un (`importe::continue_par`).
    pub fn importe_que_continue(&self, carte: &crate::saisie::Carte) -> R<Option<crate::importe::Importe>> {
        self.noter(|| Question::ImporteQueContinue { carte: carte.clone() }, || crate::importe::continue_par(&self.lu, carte))
    }

    /// L'ENGAGEMENT `o` EXISTE-T-IL POUR UN CALCUL ? Ce qui n'est pas valide n'existe pas (Leandre, 09/12/2026 : « Il n'y a
    /// que ce qu'on valide qui existe ») : un engagement valide, ou rouvert pour etre modifie (il a existe et existe
    /// encore : un CDI ne se quitte pas parce qu'une paie n'est pas validee), et celui dont la validation est en cours
    /// sous cette porte (`etats::EnValidation`), qui se calcule comme elle l'ecrira. Une carte en saisie d'un autre
    /// engagement n'entre dans aucun calcul.
    fn existe(&self, o: &crate::stock::Objet) -> bool {
        o.carte_validee().is_some() || self.validation.porte(o.place)
    }

    /// LE PREMIER JOUR OU UN ENGAGEMENT QUI EXISTE (`existe`) NOMME LE SALARIE `cle`, valide ou importe, tel que sa
    /// validation le dit, lu au stock (`stock::Stock::du_dossier`) ; aucun : `None`. D'ou part son anciennete quand sa fiche
    /// ne la dit pas (`calcul::DebutDeLAnciennete`, qui prend aussi le debut de la carte calculee) : le calcul ne recoit
    /// que ce jour, pas le stock.
    pub fn premier_engagement(&self, cle: &IdSalarie) -> R<Option<socle::date::Jour>> {
        self.noter(
            || Question::PremierEngagement { salarie: cle.clone() },
            || {
                let objets = crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.objets()?;
                Ok(objets
                    .iter()
                    .filter_map(|o| match o.carte_validee() {
                        Some(c) => Some(c),
                        None => self.validation.porte(o.place).then(|| o.carte()),
                    })
                    .filter(|c| c.salarie.as_ref() == Some(cle))
                    .filter_map(|c| c.debut)
                    .min())
            },
        )
    }

    /// LES MOIS QUE TOUCHENT LES ENGAGEMENTS QUI EXISTENT (`existe`), jusqu'a `courant` (`stock::Stock::mois_des_existants`) :
    /// ceux dont un panier peut lire le passe.
    pub(crate) fn mois_saisis(&self, courant: Mois) -> R<Vec<Mois>> {
        self.noter(|| Question::MoisSaisis { courant }, || crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.mois_des_existants(courant, |o| self.existe(o)))
    }

    /// Les engagements de la compagnie, tels qu'ecrits.
    fn objets(&self) -> R<Vec<crate::stock::Objet>> {
        crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.objets()
    }

    /// LE DEBUT DU CONTRAT DONT LA REPRISE DES CONGES DATEE DU `date` EST, parmi ceux du salarie de la carte `e`, elle comprise
    /// (`conges::contrat_de_la_reprise`).
    pub(crate) fn contrat_de_la_reprise(&self, e: &crate::saisie::Carte, date: &socle::date::Jour) -> R<Option<socle::date::Jour>> {
        self.noter(|| Question::ContratDeLaReprise { carte: e.clone(), date: *date }, || crate::conges::contrat_de_la_reprise(&self.objets()?, e, date))
    }

    /// LE CDD QUE LE CDI DE LA CARTE `e` POURSUIT, s'il en est un (`solde::cdd_poursuivi`).
    pub(crate) fn cdd_poursuivi(&self, e: &crate::saisie::Carte) -> R<crate::solde::AvantLeCdi> {
        self.noter(|| Question::CddPoursuivi { carte: e.clone() }, || crate::solde::cdd_poursuivi(&self.objets()?, e))
    }

    /// LES JOURS DE PRESENCE DU SALARIE DE LA CARTE `e` AVANT ELLE, ses autres contrats ajoutes (`presence::jours_avant`).
    pub(crate) fn jours_de_presence_avant(&self, e: &crate::saisie::Carte) -> R<socle::date::Duree<socle::date::EnJours>> {
        self.noter(|| Question::JoursDePresenceAvant { carte: e.clone() }, || crate::presence::jours_avant(&self.objets()?, e))
    }

    /// LE DEBUT DU SERVICE QUE COMPTENT L'ANCIENNETE D'UNE FIN DE CONTRAT (le preavis, l'indemnite de rupture : R1234-1, « par
    /// annee de service dans l'entreprise ») : le debut du
    /// contrat de la carte `e`, avance de la duree du CDD qu'il continue (`cdd_poursuivi`), sans le temps qui les separe : « Le salarie conserve l'anciennete qu'il avait
    /// acquise au terme du contrat de travail a duree determinee » (C. trav. L1243-11,
    /// `atelier/reference/sources/legifrance-20261105/legifrance-code-travail-L1243-5-a-L1243-12-20261105.txt`, l. 96-102).
    pub(crate) fn debut_du_service(&self, e: &crate::saisie::Carte) -> R<socle::date::Jour> {
        match self.cdd_poursuivi(e)?.cdd() {
            Some(cdd) => crate::conges::debut_de(e)?.avant(cdd.duree()),
            None => crate::conges::debut_de(e),
        }
    }

    /// LES MOIS QUE LE SALAIRE DE REFERENCE PEUT LIRE (R1234-4, la « duree de service ») : le debut du premier contrat, celui du CDD que le CDI
    /// de la carte `e` continue, sinon le sien ; et les mois entiers sans contrat entre les deux, qui ne sont pas des mois de service.
    pub(crate) fn mois_de_service(&self, e: &crate::saisie::Carte) -> R<(socle::date::Jour, Vec<Mois>)> {
        let debut = crate::conges::debut_de(e)?;
        Ok(match self.cdd_poursuivi(e)?.cdd() {
            Some(cdd) => {
                let sans_contrat = cdd.fin().mois_civil().suivant().jusqu_a(debut.mois_civil()).into_iter().filter(|m| *m < debut.mois_civil()).collect();
                (cdd.debut(), sans_contrat)
            }
            None => (debut, Vec::new()),
        })
    }

    /// Ce que propose la case « Suite du CDD » de la carte `e` (`solde::suite_d_un_cdd`), que la carte montre : aucun calcul ne la lit ici.
    pub fn suite_d_un_cdd(&self, e: &crate::saisie::Carte) -> R<Option<bool>> {
        crate::solde::suite_d_un_cdd(&self.objets()?, e)
    }

    /// LE DEBUT DU CDI QUI CONTINUE LE CONTRAT DE LA CARTE `e`, fini le `fin`, s'il en est un (`solde::cdi_a_l_issue`).
    pub(crate) fn cdi_a_l_issue(&self, e: &crate::saisie::Carte, fin: &socle::date::Jour) -> R<Option<socle::date::Jour>> {
        self.noter(|| Question::CdiALIssue { carte: e.clone(), fin: *fin }, || crate::solde::cdi_a_l_issue(&self.objets()?, crate::solde::ContratDuSalarie::de_la_carte(e), fin, |o| self.jour_du_dernier_paiement(o, fin)))
    }

    /// UN CONTRAT QUI AFFILIE LE SALARIE `salarie` AUX ORGANISMES DES PERMANENTS COMMENCE-T-IL LE `jour` ? Les engagements des fichiers qui se lisent : celui
    /// qui ne se lit pas ne ferme pas la declaration d'un autre mois.
    pub fn une_affiliation_de_permanent_commence(&self, salarie: &IdSalarie, jour: socle::date::Jour) -> R<bool> {
        let stock = crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?;
        for c in crate::solde::contrats_du_salarie(stock.objets_des_fichiers_lus(), salarie) {
            if c.carte.debut_lu() == Some(jour) && c.nature()?.is_some_and(|n| droit::caisse_conges::affilie_comme_permanent(&n)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// CE QUE CHAQUE CONTRAT VALIDE DU SALARIE `salarie` QUI FINIT DEVIENT A SA FIN, sous son numero : le mois de sa fin, et le debut du CDI
    /// qui le continue. Aucun, si le salarie n'a pas de CDI ; un contrat repris dont la nature reste a dire n'y est pas. Seuls se lisent les fichiers qui se lisent : celui qui ne se lit
    /// pas attend, et ses paies avec lui.
    pub(crate) fn suites_des_cdd(&self, salarie: &IdSalarie) -> R<std::collections::BTreeMap<crate::numeros::NumeroContrat, (Mois, Option<socle::date::Jour>)>> {
        let stock = crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?;
        let objets = stock.objets_des_fichiers_lus();
        let mut out = std::collections::BTreeMap::new();
        let mut un_cdi = false;
        for c in crate::solde::contrats_du_salarie(objets, salarie) {
            un_cdi |= c.nature()?.is_some_and(|n| n.duree_indeterminee);
        }
        if !un_cdi {
            return Ok(out);
        }
        for c in crate::solde::contrats_du_salarie(objets, salarie) {
            let (Some(numero), Some(fin)) = (&c.carte.numero, c.carte.fin_lue()) else { continue };
            if c.nature()?.is_some_and(|n| !n.duree_indeterminee) {
                let cdi = crate::solde::cdi_a_l_issue(objets, c, &fin, |o| self.jour_du_dernier_paiement(o, &fin))?;
                out.insert(numero.clone(), (fin.mois_civil(), cdi));
            }
        }
        Ok(out)
    }

    /// Le jour ou se paie la derniere paie du contrat `o`, fini le `fin` : celui que dit son dernier mois, sinon celui de la
    /// configuration (`droit::versement::Versement`).
    fn jour_du_dernier_paiement(&self, o: &crate::stock::Objet, fin: &socle::date::Jour) -> R<socle::date::Jour> {
        let mois = fin.mois_civil();
        match o.vue(mois, &self.lu.catalogues)?.and_then(|c| c.date_paiement) {
            Some(dit) => Ok(dit),
            None => droit::versement::Versement::de_la_fiche(&self.lu.entreprise.au(&mois.dernier_jour()), &*o.carte().nature_lue()?)?.jour(mois, *fin),
        }
    }

    /// LES CARTES VALIDES DU SALARIE `salarie` DANS L'ECRAN DE `mois`, sous la validation de la porte (`etats::cartes_validees`).
    pub(crate) fn cartes_validees(&self, mois: Mois, salarie: &IdSalarie) -> R<Vec<crate::saisie::Carte>> {
        self.noter(
            || Question::CartesValidees { mois, salarie: salarie.clone() },
            || crate::etats::cartes_validees(&self.lu, &*crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?, mois, salarie, &self.validation),
        )
    }

    /// L'HISTORIQUE DES ENGAGEMENTS VALIDES DU SALARIE `salarie` JUSQU'A `jusqu_a`, mois par mois (`stock::Stock::mois_valides`).
    pub(crate) fn mois_valides(&self, salarie: &IdSalarie, jusqu_a: Mois) -> R<Arc<Vec<crate::stock::MoisValide>>> {
        self.noter(|| Question::MoisValides { salarie: salarie.clone(), jusqu_a }, || crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.mois_valides(salarie, jusqu_a))
    }

    /// LES ENGAGEMENTS QUI TOUCHENT `mois`, tels qu'ecrits (`stock::Stock::du_mois`).
    pub(crate) fn du_mois(&self, mois: Mois) -> R<Vec<crate::stock::Objet>> {
        self.noter(|| Question::DuMois { mois }, || crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.du_mois(mois))
    }

    /// L'ENGAGEMENT ECRIT A `place`, S'IL TOUCHE `mois` EN Y ETANT COMMENCE AVANT ET ENCORE EN SAISIE : celui dont le calcul
    /// de sa carte prend les mois d'avant (`etats::CommeLeurValidation::calculer`). Ni un engagement valide, ni un
    /// engagement tout entier repris d'un ancien logiciel, ni un engagement retire, ni une carte sans salarie ou sans
    /// dates. La reponse ne porte que lui : la saisie d'une autre carte n'y change rien.
    pub(crate) fn en_saisie_avant(&self, mois: Mois, place: crate::stock::PlaceEcrite) -> R<Option<crate::stock::Objet>> {
        self.noter(
            || Question::EnSaisieAvant { mois, place },
            || {
                let objets = crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.du_mois(mois)?;
                Ok(objets.into_iter().find(|o| {
                    o.place == place && o.fichier < mois && !o.est_valide() && !o.importe_seul() && !o.est_non_actif() && o.carte().salarie.is_some() && o.carte().debut_lu().is_some()
                }))
            },
        )
    }

    /// LA SAISIE DE `mois` QUE LE CALCUL DES ENGAGEMENTS DE RANGS `rangs` LIT (`etats::saisie_des_rangs`).
    pub(crate) fn saisie_des_rangs(&self, mois: Mois, rangs: &[crate::saisie::RangDansLeMois]) -> R<(crate::saisie::VueDuMois, BTreeMap<crate::saisie::RangDansLeMois, usize>, Vec<crate::stock::Objet>)> {
        self.noter(
            || Question::SaisieDesRangs { mois, rangs: rangs.to_vec() },
            || crate::etats::saisie_des_rangs(&self.lu, &*crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?, mois, rangs),
        )
    }

    /// LE CONTRAT N° `numero` DU SALARIE `salarie`, s'il en est un (`stock::Stock::du_contrat`).
    pub(crate) fn du_contrat(&self, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> R<Option<crate::stock::Objet>> {
        self.noter(
            || Question::DuContrat { salarie: salarie.clone(), numero: numero.clone() },
            || crate::stock::Stock::du_dossier(&self.lu.racine, &self.lu.catalogues)?.du_contrat(salarie, numero),
        )
    }

    /// LA SAISIE `data` AVEC LES PAIES ECRITES DE SES CARTES VALIDES (`etats::avec_les_paies_ecrites`).
    #[cfg(feature = "saisie")]
    pub(crate) fn avec_les_paies_ecrites(&self, data: &crate::saisie::VueDuMois) -> R<crate::saisie::VueDuMois> {
        let places = || data.engagements.iter().map(|c| c.place).collect();
        self.noter(|| Question::AvecLesPaiesEcrites { data: data.clone(), places: places() }, || crate::etats::avec_les_paies_ecrites(&self.lu, data))
    }

    /// LES PAGES ECRITES DE L'ENGAGEMENT `o`, chapitre par chapitre (`paies::presentes`) : celles de sa validation, ou de
    /// celle qu'il garde quand on l'a modifie.
    pub(crate) fn pages_ecrites(&self, o: &crate::stock::Objet) -> R<std::collections::BTreeMap<Mois, crate::paies::Chapitre>> {
        let carte = o.carte();
        let question = match (&carte.salarie, &carte.numero) {
            (Some(salarie), Some(numero)) => Some(Question::PagesEcrites { salarie: salarie.clone(), numero: numero.clone() }),
            _ => None,
        };
        self.noter_si(question, || crate::paies::presentes(&self.lu.racine, o))
    }

    /// LES RAPPELS DE SALAIRE DU MOIS `r` DU CONTRAT `o` VERSES ENTRE `r` ET `verse` (`etats::rappels_verses_avant`).
    pub(crate) fn rappels_verses_avant(&self, o: &crate::stock::Objet, porteur: bool, r: Mois, verse: Mois) -> R<Vec<crate::LignePaie>> {
        let carte = o.carte();
        let question = match (&carte.salarie, &carte.numero) {
            (Some(salarie), Some(numero)) => Some(Question::RappelsVersesAvant { salarie: salarie.clone(), numero: numero.clone(), porteur, r, verse }),
            _ => None,
        };
        self.noter_si(question, || crate::etats::rappels_verses_avant(&self.lu, o, porteur, r, verse))
    }

    /// LES IMPREVUS DU SALARIE `cle` (la cle de sa fiche), tels que le magasin les range (`imprevus::du_salarie`).
    pub fn imprevus_du_salarie(&self, cle: &IdSalarie) -> R<Vec<Imprevu>> {
        self.noter(|| Question::ImprevusDuSalarie { salarie: cle.clone() }, || crate::imprevus::du_salarie(&self.lu.racine, cle))
    }

    /// Les imprevus du salarie `fiche` (la cle de sa fiche, ou le refus de qui n'en a pas), lus une fois
    /// (`imprevus::lus_du_salarie`) : ceux que porte le panier d'une paie, et que recoit qui construit sa fiche
    /// hors de son calcul (`calcul::fiche_de_l_engagement`). Sans fiche, le refus se garde pour qui s'en sert.
    pub(crate) fn imprevus_lus(&self, fiche: R<IdSalarie>) -> crate::imprevus::ImprevusLus {
        match fiche {
            Ok(cle) => {
                let lus = crate::imprevus::lus_du_salarie(&self.lu.racine, &cle);
                if let Some(c) = &self.carnet {
                    c.noter(Some(Question::ImprevusLus { salarie: cle }), &lus, &self.validation);
                }
                lus
            }
            Err(e) => crate::imprevus::ImprevusLus::refus(e),
        }
    }

}

/// LES MOIS D'AVANT QUE LIT LA PAIE D'UN ENGAGEMENT DE `mois`, et eux seuls : ceux de son annee civile avant lui. Les
/// cumuls de l'annee les parcourent tous (`conges::cumul_de_l_annee`, les transports, les kilometres, le plafond, la
/// retraite), quelle que soit la ligne qui les demande : le versé de l'annee se prend entier. Les heures
/// supplementaires comptent l'annee que dit la compagnie (`mois_de_l_annee_des_heures`). Les lecteurs du passe qui ne sont pas la paie d'un engagement disent leurs mois eux-memes, chacun par sa regle (le
/// compteur de conges, `conges::avant_le_mois` ; le solde, `solde::bruts_precedents` ; les indemnites journalieres,
/// `maintien::ij_de_principe`).
pub(crate) fn mois_lus(mois: Mois) -> BTreeSet<Mois> {
    mois.annee().les_mois().into_iter().filter(|m| *m < mois).collect()
}

/// LES MOIS D'AVANT `mois` DANS L'ANNEE DES HEURES SUPPLEMENTAIRES qui commence en `debut` : celle de
/// `droit::en_attente::AnneeDesHeures` quand `debut` est vide (`droit::fiche::DebutAnneeHeuresSupplementaires`) ; sinon, depuis le dernier `debut` qui n'est pas apres
/// `mois`, ce qui peut prendre des mois de l'annee civile d'avant (septembre a decembre pour une annee de septembre).
pub(crate) fn mois_de_l_annee_des_heures(mois: Mois, debut: Option<socle::mois::MoisDeLAnnee>) -> R<Vec<Mois>> {
    let Some(debut) = debut else {
        return Ok(droit::regles::regles()?.en_attente.annee_des_heures.sans_date.fait(|c| match c {
            droit::en_attente::AnneeSansDate::Civile => mois_lus(mois).into_iter().collect(),
        }));
    };
    let cette_annee = mois.annee().mois(debut);
    let premier = if cette_annee <= mois { cette_annee } else { mois.annee().precedente()?.mois(debut) };
    Ok(premier.jusqu_a(mois).into_iter().filter(|m| *m < mois).collect())
}

/// LE PANIER D'UNE PAIE DU SALARIE `salarie`, REMPLI D'AVANCE de ce que chacun des mois `lus` lui a apporte
/// (`etats::apports_du_mois`), comme `panier_de_l_annee` mais sur d'autres mois que l'annee civile (l'annee des heures
/// supplementaires, `mois_de_l_annee_des_heures`).
pub(crate) fn panier_des_mois<'c>(ctx: &Contexte, compagnie: &'c VariablesDeLaCompagnie, salarie: &IdSalarie, lus: Vec<Mois>) -> VariablesDUnePaie<'c> {
    let apports = lus.into_iter().map(|m| (m, crate::etats::apports_du_mois(ctx, compagnie, m, salarie))).collect();
    let imprevus = compagnie.imprevus_lus(ctx.fiche_de(salarie).map(|f| f.id));
    let premier_engagement = compagnie.premier_engagement(salarie);
    VariablesDUnePaie { salarie: salarie.clone(), passe: BTreeMap::new(), apports, du_mois: &[], imprevus, premier_engagement, refait: false }
}

/// LE PANIER DU SALARIE `salarie` (la cle de sa fiche), REMPLI D'AVANCE sur les mois `lus` : le passe de chacun
/// (`etats::passe_du_mois`, sa relecture faite une fois par geste), et son refus a lui.
pub(crate) fn panier<'c>(ctx: &Contexte, compagnie: &'c VariablesDeLaCompagnie, salarie: &IdSalarie, lus: BTreeSet<Mois>) -> VariablesDUnePaie<'c> {
    let passe = lus.into_iter().map(|m| (m, crate::etats::passe_du_mois(ctx, compagnie, m, salarie))).collect();
    let imprevus = compagnie.imprevus_lus(ctx.fiche_de(salarie).map(|f| f.id));
    let premier_engagement = compagnie.premier_engagement(salarie);
    VariablesDUnePaie { salarie: salarie.clone(), passe, apports: BTreeMap::new(), du_mois: &[], imprevus, premier_engagement, refait: false }
}

/// LE PANIER D'UNE PAIE DE `mois` DU SALARIE `salarie` (la cle de sa fiche), REMPLI D'AVANCE de ce que chaque mois d'avant
/// de son annee (`mois_lus`) lui a apporte (`etats::apports_du_mois`) : les cumuls de l'annee le lisent, sans relire une
/// paie. Le passe d'aucun mois n'y est.
pub(crate) fn panier_de_l_annee<'c>(ctx: &Contexte, compagnie: &'c VariablesDeLaCompagnie, salarie: &IdSalarie, mois: Mois) -> VariablesDUnePaie<'c> {
    let apports = mois_lus(mois).into_iter().map(|m| (m, crate::etats::apports_du_mois(ctx, compagnie, m, salarie))).collect();
    let imprevus = compagnie.imprevus_lus(ctx.fiche_de(salarie).map(|f| f.id));
    let premier_engagement = compagnie.premier_engagement(salarie);
    VariablesDUnePaie { salarie: salarie.clone(), passe: BTreeMap::new(), apports, du_mois: &[], imprevus, premier_engagement, refait: false }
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
    /// La paie qu'il sert refait celle d'un ancien logiciel (`en_refaisant`).
    refait: bool,
}

/// CE QUE LE SALARIE A RECU UN MOIS D'AVANT, tel que les calculs le lisent, rempli d'avance (`etats::passe_du_mois`) :
/// ses paies validees, relues ; ce qui lui a ete verse (ses paies validees, puis celles reprises d'un ancien logiciel
/// qu'aucune d'elles ne paie aussi). Chaque lecture garde son refus a elle. Chaque paie validee relue s'y garde a son
/// rang (`relues`) : la derniere paie d'un contrat fini, base de son versement de rappels, s'y prend
/// (`etats::derniere_paie`). Les cumuls de l'annee ne le lisent pas : ils lisent ce que chaque mois a apporte
/// (`annee::ApportsDUnMois`).
#[derive(Debug)]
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

    /// Le meme panier, pour refaire une paie de l'ancien logiciel (`refait`), que la comparaison met a cote de la sienne : elle
    /// se calcule seule, sans rattraper les mois repris d'avant.
    pub(crate) fn en_refaisant(self, refait: bool) -> VariablesDUnePaie<'c> {
        VariablesDUnePaie { refait, ..self }
    }

    /// La paie refait-elle celle d'un ancien logiciel ?
    pub(crate) fn refait_une_reprise(&self) -> bool {
        self.refait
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
                format!(socle::du_logiciel!("Le calcul lit les paies {} que son panier n'a pas."), socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee))),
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
                format!(socle::du_logiciel!("Le calcul lit ce que {} a apporté à l'année, que son panier n'a pas."), m.libelle(socle::mois::Graphie::Accentuee)),
            )
        })?;
        vue(apports.as_ref().map_err(Clone::clone)?).clone()
    }

    /// Ce qui lui a ete verse en `m`, tel que les cumuls de l'annee le lisent : l'apport de chaque paie validee, puis
    /// chaque paie reprise qu'elles ne paient pas.
    pub(crate) fn versees_dans_l_annee(&self, m: Mois) -> R<Vec<crate::annee::VerseeDansLAnnee>> {
        self.apportee(m, |a| &a.versees)
    }

    /// Ses paies de `m` reprises d'un ancien logiciel, qu'aucune paie d'ici ne paie aussi.
    pub(crate) fn reprises(&self, m: Mois) -> R<Vec<crate::importe::PaieReprise>> {
        self.apportee(m, |a| &a.reprises)
    }

    /// Ce que ses paies de `m` qui se regularisent, et ses versements de rappels, ajoutent a la masse du plafond.
    pub(crate) fn masse_du_plafond(&self, m: Mois) -> R<Vec<droit::plafond::AnneeAnterieure>> {
        self.apportee(m, |a| &a.regularisees)
    }

    /// Ce que chacune de ses paies validees de `m` compte pour la limite de la prevoyance (`annee::ALaLimite`), ou le refus
    /// qui nomme sa page.
    pub(crate) fn a_la_limite(&self, m: Mois) -> R<Vec<R<crate::annee::ALaLimite>>> {
        self.apportee(m, |a| &a.prevoyance)
    }

    /// Ce que ses paies et versements de contrats d'intermittent de `m` ajoutent a l'annee de sa retraite complementaire.
    pub(crate) fn masse_de_la_retraite(&self, m: Mois) -> R<Vec<droit::plafond::AnneeAnterieure>> {
        self.apportee(m, |a| &a.intermittentes)
    }
}
