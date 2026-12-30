//! Les conges payes d'un permanent, et les lignes de son mois : d'une saisie de permanent aux lignes d'un bulletin
//! (`lignes_du_mois`), et son compteur de conges payes. Les jours et l'indemnite retenue sont la regle du droit
//! (`droit::conges`, `droit::permanents`).
//!
//! Le compteur se tire des paies validees d'un contrat (`CompteDuContrat`, `variables::VariablesDUnePaie::validees`), et d'elles seules : leur presence,
//! leurs jours pris, leur brut. Ce qui n'est pas valide n'est pas paye, et aucun mois ne se calcule pour un autre. La
//! validation ecrit dans chaque paie le compteur que son bulletin montre et le compteur avant son mois
//! (`compteur_ecrit`, `Avant`) ; le bulletin et la provision lisent le premier, le mois suivant reprend le second et n'y
//! ajoute que les paies du mois d'avant (`suivant`) : un mois ne relit pas les mois d'avant. Sans etat ecrit au mois
//! d'avant (le premier mois paye, un mois sans paie), le compteur se tire de chaque mois de la periode.


use droit::fiche::Lue;


use crate::calcul::Paie;
use crate::etats::PaieAnterieure;
use crate::annee::VerseeDansLAnnee;
use crate::variables::VariablesDUnePaie;
use crate::saisie::{Carte, CongePris};
use droit::clauses;
use droit::contexte::{Contexte, IdSalarie};
use droit::natures::AuMois;
use socle::date::{Duree, EnJours, Jour, Periode, PeriodeOuverte};
use socle::mois::Mois;
use crate::ligne::PaiementDeLigne;
use crate::{Avis, LignePaie};
use droit::feries;
use socle::texte::{euros, virgule};
use socle::echec::R;
use socle::grandeurs::{au_centieme_au_pair, courte, Grandeur, Heures, HeuresSupplementaires, Jours, JoursOuvrables, Montant, NombreDeMois, NonNul, Par};
use droit::avis::textes;
use droit::conges::{jours_ouvrables, IndemniteDesJours};
use droit::{detail, dit};
use droit::permanents::{duree_du_conge, jours_acquis, jours_par_quatre_semaines, periode_de_reference, plafonner, Acquisition};
use droit::catalogue::CodeDeRubrique;

/// La rubrique du salaire d'un mois (ou de sa part), et celle de la retenue des conges payes pris.
pub const MOIS_PAYE: droit::catalogue::RegleDeRubrique = droit::catalogue::RegleDeRubrique::du_moteur("mois");
const ABSENCE_CONGES_PAYES: CodeDeRubrique = CodeDeRubrique::du_moteur("absence_conges_payes");

// ------------------------------------------------------------ les aides

/// Le salarie que nomme en tete ce que le moteur dit d'un engagement paye au mois (`crate::salarie_nomme`).
pub(crate) fn qui(ctx: &Contexte, e: &Carte) -> String {
    crate::salarie_nomme(ctx, e.salarie.as_ref())
}

/// Le salarie que la carte `e` ecrit ; refus s'il n'est pas dit.
pub(crate) fn salarie_de(e: &Carte) -> R<&droit::contexte::IdSalarie> {
    e.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))
}

/// Le debut que la carte `e` ecrit, lu ; refus s'il n'est pas dit.
pub(crate) fn debut_de(e: &Carte) -> R<Jour> {
    e.debut.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))
}

/// La regle qui paie le mois incomplet `presence` (le contrat borne au `mois`) du contrat de `salarie`
/// (`droit::periodes::regle_du_mois_incomplet`) : la convention de l'entreprise, le statut de la fiche
/// (`calcul::statut_de`), et si le contrat commence ou finit dans le mois.
pub(crate) fn regle_du_mois_incomplet(ctx: &Contexte, salarie: &IdSalarie, presence: &Periode, mois: Mois) -> R<droit::periodes::RegleDuMoisIncomplet> {
    let fiche = ctx.fiche_de(salarie)?;
    let statut = crate::calcul::statut_de(&fiche)?;
    Ok(droit::periodes::regle_du_mois_incomplet(ctx.entreprise.idcc.dite(), statut, *presence != Periode::du_mois(mois)))
}

/// L'horaire de `salarie` pour le `mois` (`droit::periodes::Horaire`) : ses jours travailles,
/// lus sur sa fiche (`droit::conges::JoursTravailles`), et les feries chomes du mois que l'entreprise ne lui doit pas
/// (`droit::conges::feries_non_payes`, L3133-3), son anciennete comptee depuis sa fiche (« Dans la compagnie depuis »)
/// ou depuis son embauche, quand ce contrat l'est (`calcul::DebutDeLAnciennete`) ; ni l'une ni l'autre : refus.
pub(crate) fn horaire_du_mois(
    ctx: &Contexte,
    au: &AuMois,
    salarie: &IdSalarie,
    debut_contrat: &Jour,
    premier: R<Option<Jour>>,
    mois: Mois,
) -> R<droit::periodes::Horaire> {
    let fiche = ctx.fiche_de(salarie)?;
    let jours = droit::conges::JoursTravailles::de_la_fiche(&fiche, au)?;
    let depuis = crate::calcul::DebutDeLAnciennete::de(&fiche, *debut_contrat, premier)?.jour(&fiche)?;
    let feries_non_payes = droit::conges::feries_non_payes(&Periode::du_mois(mois), ctx.entreprise.feries_chomes(), &jours, &depuis)?;
    Ok(droit::periodes::Horaire { jours, feries_non_payes })
}

/// CE QUE PAIE UNE LIGNE DE `montant` POUR `jours` : la ligne paie son taux par ses jours, au centime
/// (`calcul::lignes_brut`) ; un taux arrondi au centime paierait un autre montant que celui qui est retenu. Le taux
/// garde toute sa precision, et le produit retombe sur le montant.
pub(crate) fn des_jours(montant: Montant, jours: JoursOuvrables) -> R<PaiementDeLigne> {
    let chacun = NonNul::de(jours).ok_or_else(|| socle::refus!(socle::du_logiciel!("Une indemnité de {} se paie pour aucun jour."), euros(montant)))?;
    en_jours_de_ligne(jours, montant.par(chacun))
}

/// `jours` a `prix` chacun, sur une ligne de paie.
fn en_jours_de_ligne(jours: JoursOuvrables, prix: Par<Montant, JoursOuvrables>) -> R<PaiementDeLigne> {
    let (quantite, taux) = jours.sur_une_ligne(prix, droit::regles::regles()?.ce_que_comptent_les_lignes.jours_de_conge.compte);
    Ok(PaiementDeLigne::Jours(quantite, taux).courte())
}

/// LE SALAIRE MENSUEL BRUT d'un contrat paye au mois, son echelle gardee : la carte le dit (il se lit sur le contrat
/// signe), ou le calcul refuse en nommant la case.
pub(crate) fn salaire_mensuel(ctx: &Contexte, e: &Carte) -> R<Par<Montant, NombreDeMois>> {
    match &e.salaire_mensuel {
        Some(s) => Ok(*s),
        None => Err(socle::refus!(
            "{} : saisissez le salaire mensuel brut de son {}, dans la case « Salaire mensuel brut ».\n\
             Il se lit sur le contrat signé.",
            qui(ctx, e),
            e.nature_lue()?.libelle
        )),
    }
}

/// LES HEURES PAR MOIS DU CONTRAT d'un salarie au mois (S21.G00.40.013) : celles que la carte dit
/// (`droit::natures::Nature::heures_par_mois_du_contrat`, la seule lecture de la case) ; vide ou nulle, le calcul la
/// demande, en nommant le salarie.
pub(crate) fn quotite_du_contrat(ctx: &Contexte, e: &Carte, nat: &droit::natures::Nature) -> R<Par<Heures, NombreDeMois>> {
    nat.heures_par_mois_du_contrat(e.quotite_contrat).map_err(|x| x.reformuler(|p| format!("{} : {}", qui(ctx, e), p)))
}

/// La duree legale d'un contrat au mois que sa nature porte (`quotite_reference_defaut`, C. trav. L. 3121-27, dans
/// `contrats-base.json`), en heures par mois.
fn duree_legale(nat: &droit::natures::Nature) -> R<Par<Heures, NombreDeMois>> {
    nat.quotite_reference_defaut().ok_or_else(|| socle::echec::livree(&droit::natures::BASE, "quotite_reference_defaut"))
}

/// LES HEURES PAR MOIS D'UN TEMPS PLEIN pour la carte `e` : la plus courte de la duree legale et de la quotite de reference
/// qu'elle dit (C. trav. L3123-1) ; en dessous, c'est un temps partiel.
fn temps_plein(ctx: &Contexte, e: &Carte, nat: &droit::natures::Nature) -> R<Par<Heures, NombreDeMois>> {
    let legale = duree_legale(nat)?;
    match e.quotite_reference {
        Some(r) if !r.est_nul() => Ok(r.min(legale)),
        Some(_) => Err(socle::refus!("{} : la quotité de référence saisie est nulle : elle dit la durée collective du travail de l'entreprise (en heures par mois), ou ne se saisit pas à la durée légale.", qui(ctx, e))),
        None => Ok(legale),
    }
}

/// LE CONTRAT DE LA CARTE `e` CHANGE-T-IL EN COURS DE `mois` (`periodes::CeQuiCoupe`), et y etait-il a temps plein avant le
/// changement ? Ses heures en plus d'avant se disent alors a part (`carte::FaitQuiOuvre::ChangeCeMois`). `None` : il ne
/// change pas, ou sa carte n'est pas encore remplie.
pub fn a_temps_plein_avant_le_changement(ctx: &Contexte, e: &Carte, mois: Mois) -> R<Option<bool>> {
    let nat = e.nature_lue()?;
    let (Some(salarie), Some(_), Some(contrat)) = (e.salarie.as_ref(), nat.au_mois(), e.contrat()?) else { return Ok(None) };
    if nat.stage() {
        return Ok(None);
    }
    let nomme = qui(ctx, e);
    let presence = crate::contrat_dans_le_mois(&contrat, mois, &nomme)?;
    let coupe = crate::periodes::CeQuiCoupe { salarie, avant: e.avant.as_ref(), date_modification: e.date_modification, fin_d_apprentissage: e.fin_d_apprentissage, qui: &nomme };
    if coupe.bornes(ctx, &presence)?.len() < 2 {
        return Ok(None);
    }
    let d_alors = match &e.avant {
        Some(a) => a.quotite_contrat,
        None => e.quotite_contrat,
    };
    let reference = temps_plein(ctx, e, &nat)?;
    Ok(d_alors.map(|h| h >= reference))
}

/// LES HEURES DE PLUS DE SON CONTRAT d'un salarie au mois, une case de sa carte (`nom`) : la somme de ce qu'elle dit,
/// aucune si elle ne dit rien. Un nombre d'heures negatif se refuse en la nommant.
pub(crate) fn heures_dites<H: socle::grandeurs::SorteDHeures + std::iter::Sum>(ctx: &Contexte, e: &Carte, x: &Option<H>, nom: &str) -> R<H> {
    let h: H = x.iter().copied().sum();
    if h.en_heures() < Heures::ZERO {
        return Err(socle::refus!("{} : « {} » est négatif ({}) : une heure de plus se compte en positif.", qui(ctx, e), nom, socle::grandeurs::ecrit::texte::dit(h)));
    }
    Ok(h)
}

// -------------------------------------------------- les jours ouvrables

/// Les jours ouvrables d'un conge pris en `mois` dans une entreprise qui chome `chomes` (`droit::conges::jours_ouvrables`).
pub(crate) fn jours_ouvrables_de(c: &CongePris, mois: Mois, chomes: Option<droit::fiche::JoursFeriesChomes>) -> R<JoursOuvrables> {
    let p = c.jours(mois)?;
    jours_ouvrables(&p, chomes)
}

// ------------------------------------------------ le compteur de conges

/// Ou en est un salarie de ses conges payes, a une date. Il s'ecrit dans la paie validee (`paie_ecrite::PaieEcrite::conges`) :
/// les nombres en texte tels qu'ils sont, les jours en AAAA-MM-JJ.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompteurConges {
    pub salarie: IdSalarie,
    /// La periode de reference.
    pub periode: Periode,
    /// Jours ouvrables, compte exact.
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub acquis: JoursOuvrables,
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub pris: JoursOuvrables,
    /// L'assiette du dixieme.
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub remuneration_periode: Montant,
    /// Ce qui reste des jours acquis sur la periode precedente.
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub reports: JoursOuvrables,
    /// La periode ou le report a ete acquis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Periode>,
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub acquis_report: JoursOuvrables,
    /// L'assiette du dixieme de la periode du report (zero sans report).
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub remuneration_report: Montant,
    /// Les jours pris que l'ancien logiciel a deja imputes sur la periode en
    /// cours (reprise) : ils ne consomment pas le report.
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    pub pris_sur_la_periode: JoursOuvrables,
    pub avertissements: Vec<Avis>,
}

impl CompteurConges {
    /// Ce qui reste du report apres les jours deja pris sur la periode.
    pub fn report_restant(&self) -> JoursOuvrables {
        let pris_fifo = (self.pris - self.pris_sur_la_periode).max(JoursOuvrables::ZERO);
        (self.reports - pris_fifo).max(JoursOuvrables::ZERO)
    }

    /// L'indemnite de `jours` de conges pris sur ce compteur, le maintien `maintien` compare au total : la regle de
    /// `droit::permanents::indemnite_des_jours` (L3141-24) sur ce que le compteur a acquis.
    pub fn indemnite_des_jours(&self, jours: JoursOuvrables, maintien: Montant) -> R<IndemniteDesJours> {
        let report = Acquisition { jours: self.acquis_report, remuneration: self.remuneration_report };
        let en_cours = Acquisition { jours: self.acquis, remuneration: self.remuneration_periode };
        droit::permanents::indemnite_des_jours(jours, self.report_restant(), report, en_cours, maintien)
    }

    pub fn solde(&self) -> JoursOuvrables {
        self.acquis + self.reports - self.pris
    }
}

/// Des jours de conges avec leur mot (« 2,5 jours », « 1 jour »).
pub(crate) fn en_jours<G: Grandeur + std::ops::Neg<Output = G>>(j: G) -> String {
    let j = au_centieme_au_pair(j);
    format!("{} {}", jours_dits(j), if socle::texte::au_pluriel(j) || socle::texte::au_pluriel(-j) { "jours" } else { "jour" })
}

/// Des jours de conges tels qu'une phrase les dit : au centieme.
pub(crate) fn jours_dits<G: Grandeur>(j: G) -> String {
    socle::texte::virgule(au_centieme_au_pair(j))
}

/// LE CONTRAT DONT LE COMPTE DE CONGES SE TIENT. Chaque contrat a le sien : L3141-28, celui qui finit paie « la fraction de
/// congé dont il n'a pas bénéficié », et celui d'apres n'a que ce qu'il fait gagner lui-meme. Seul un CDI qui poursuit un
/// CDD garde le compte de ce CDD : son indemnite « est versée à la fin du contrat, sauf si le contrat à durée déterminée se
/// poursuit par un contrat de travail à durée indéterminée » (L1242-16).
pub(crate) struct CompteDuContrat {
    salarie: IdSalarie,
    /// La cle de la fiche du salarie.
    cle: IdSalarie,
    debut: Jour,
    /// Le CDD qu'il poursuit, dont il garde le compte ; aucun si l'employeur ne tenait pas les conges de ce CDD, ou
    /// les a deja payes : ses jours ne se paient pas deux fois.
    cdd: Option<Periode>,
    /// La reprise de l'ancien logiciel que sa fiche porte (`conges_reprise`), quand elle est de ce contrat ; et ses nombres.
    reprise_ecrite: Option<droit::fiche::CongesReprise>,
    reprise: Option<Reprise>,
}

impl CompteDuContrat {
    /// Le compte du contrat paye au mois de la carte `e`. La reprise n'est que d'un contrat (`contrat_de_la_reprise`) : celui-ci,
    /// ou le CDD qu'il poursuit.
    pub(crate) fn de(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &AuMois, e: &Carte) -> R<CompteDuContrat> {
        let salarie = salarie_de(e)?;
        let debut = debut_de(e)?;
        let cle = cle_de_fiche(ctx, salarie)?;
        let ecrite = reprise_ecrite(ctx, au, salarie)?;
        let de_la_reprise = match ecrite.as_ref().and_then(|r| r.date.dite()) {
            Some(date) => Some(compagnie.contrat_de_la_reprise(e, date)?),
            None => None,
        };
        let cdd = match compagnie.cdd_poursuivi(e)?.cdd() {
            Some(cdd) => match conges_dus_par_le_cdd(ctx, compagnie, &cle, &cdd)? {
                Some(dus) => Some(cdd).filter(|_| dus),
                None => Some(cdd).filter(|c| de_la_reprise == Some(Some(c.debut()))),
            },
            None => None,
        };
        let sienne = match de_la_reprise {
            Some(contrat) => contrat.is_some_and(|d| d == debut || cdd.is_some_and(|c| c.debut() == d)),
            None => true,
        };
        let reprise_ecrite = ecrite.filter(|_| sienne);
        let reprise = reprise_ecrite.as_ref().map(reprise_lue).transpose()?.flatten();
        Ok(CompteDuContrat { salarie: salarie.clone(), cle, debut, cdd, reprise_ecrite, reprise })
    }

    /// Le compte, au premier jour paye ici, du contrat que la reprise de la fiche continue ; `None` sans reprise.
    fn a_la_reprise(ctx: &Contexte, au: &AuMois, salarie: &IdSalarie) -> R<Option<CompteDuContrat>> {
        let reprise_ecrite = reprise_ecrite(ctx, au, salarie)?;
        let Some(r) = reprise_ecrite.as_ref().map(reprise_lue).transpose()?.flatten() else { return Ok(None) };
        Ok(Some(CompteDuContrat { salarie: salarie.clone(), cle: cle_de_fiche(ctx, salarie)?, debut: r.date, cdd: None, reprise_ecrite, reprise: Some(r) }))
    }

    /// La cle de la fiche du salarie.
    pub(crate) fn cle(&self) -> &IdSalarie {
        &self.cle
    }

    /// Le debut du premier contrat que ce compte tient : le sien, ou celui du CDD qu'il poursuit.
    fn service(&self) -> Jour {
        match self.cdd {
            Some(cdd) => cdd.debut(),
            None => self.debut,
        }
    }

    /// La paie est-elle d'un contrat que ce compte tient ?
    fn tient(&self, p: &ApportDUnePaie) -> bool {
        p.contrat_debut == self.debut || p.contrat_debut == self.service()
    }

    /// Le debut de son service, s'il est avant `premier`, le premier mois que ce logiciel lui a paye.
    fn commence_avant(&self, premier: Mois) -> Option<Jour> {
        Some(self.service()).filter(|debut| *debut < premier.premier_jour())
    }

    /// LE COMPTEUR QUI NE COMPTE PAS TOUT : sa periode la plus ancienne (`depuis`, le debut du report, sinon de la periode
    /// en cours) commence avant le premier mois que PuppetPaie a paye a ce compte (`premier`, `Avant::premier` ; sans lui,
    /// `mois`, celui de la paie qui demande), son service a commence avant ce mois, et sa fiche ne dit pas ses conges a la
    /// reprise (`conges_reprise`). Les conges acquis avant ce mois ne se devinent pas (regle 1). Rend le debut du service et
    /// ce premier mois ; `None` : le compteur compte tout.
    pub(crate) fn sans_la_reprise(&self, depuis: &Jour, mois: Mois, premier: Option<Mois>) -> Option<(Jour, Mois)> {
        let premier = premier.into_iter().chain([mois]).min()?;
        if self.reprise.is_some() || *depuis >= premier.premier_jour() {
            return None;
        }
        self.commence_avant(premier).map(|debut| (debut, premier))
    }
}

/// L'EMPLOYEUR DOIT-IL ENCORE LES CONGES DU CDD `cdd` du salarie `cle`, lu sur sa derniere paie validee : non s'il les a payes a sa fin, ou s'il ne
/// les tient pas (`l_employeur_tient_les_conges` : la caisse des Conges Spectacles les paie). `None` : aucune paie d'ici (un contrat repris
/// d'un ancien logiciel) ; seule la reprise que sa fiche porte les dit.
fn conges_dus_par_le_cdd(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cle: &IdSalarie, cdd: &Periode) -> R<Option<bool>> {
    let dernier = cdd.fin().mois_civil();
    let v = crate::variables::panier(ctx, compagnie, cle, std::iter::once(dernier).collect());
    for p in v.validees(dernier)?.iter() {
        if p.engagement.contrat().debut() == cdd.debut() {
            return Ok(Some(lue(ctx, v.imprevus(), dernier, p)?.is_some_and(|a| !a.paye_ses_conges)));
        }
    }
    Ok(None)
}

/// LE CONTRAT DONT LA REPRISE DES CONGES EST (`conges_reprise`, datee du `date`), parmi les contrats au mois qui existent du
/// salarie de la carte `e`, elle comprise (un contrat repris dont la nature reste a dire en est un, `importe::Importe::permanent`) : le premier commence de ceux qui n'etaient pas finis a sa date. Un seul la prend :
/// ses jours ne se paient pas deux fois. Rend son debut.
pub(crate) fn contrat_de_la_reprise(objets: &[crate::stock::Objet], e: &Carte, date: &Jour) -> R<Option<Jour>> {
    let mut premier: Option<Jour> = None;
    for c in std::iter::once(crate::solde::ContratDuSalarie::de_la_carte(e)).chain(crate::solde::autres_contrats(objets, e)?) {
        let Some(debut) = c.carte.debut_lu() else { continue };
        if c.nature()?.is_none_or(|n| n.mensuelle()) && c.carte.fin_lue().is_none_or(|f| f >= *date) {
            premier = premier.into_iter().chain([debut]).min();
        }
    }
    Ok(premier)
}

/// Ce que la paie validee d'un contrat paye au mois apporte a son compteur de conges : pas une copie de la paie, ce que le
/// compteur en garde (`lue`).
#[derive(Debug, Clone)]
struct ApportDUnePaie {
    brut: Montant,
    /// Le compteur avant le mois que la paie a ecrit (`etats::CONGES_AVANT`).
    avant: Option<Avant>,
    /// La presence du mois : le contrat borne au mois (`Engagement::periode_payee`).
    presence: Periode,
    contrat_debut: Jour,
    numero: Option<crate::numeros::NumeroContrat>,
    /// Les jours de conges que la paie decompte (`conges_pris_de_la_paie`).
    pris: JoursOuvrables,
    /// Un arret de travail du contrat range dans ce mois (`imprevus`).
    arret: bool,
    /// Le contrat finit et cette paie a paye ses conges non pris (L3141-28).
    paye_ses_conges: bool,
}

/// Ce que la paie validee `p` de `mois` apporte au compteur, avec les imprevus de son salarie (`imprevus`, du panier) ;
/// `None` : l'employeur ne tient pas les conges de son contrat (`l_employeur_tient_les_conges`).
fn lue(ctx: &Contexte, imprevus: &crate::imprevus::ImprevusLus, mois: Mois, p: &Paie) -> R<Option<ApportDUnePaie>> {
    if l_employeur_tient_les_conges(p)?.is_none() {
        return Ok(None);
    }
    let eng = &p.engagement;
    let du_mois = Periode::du_mois(mois);
    let mut arret = false;
    for imp in imprevus.lus()? {
        arret |= crate::imprevus::est_un_arret(imp) && crate::imprevus::croise(imp, &du_mois)? && crate::imprevus::du_contrat(imp, &p.salarie.id, eng.numero.as_ref(), &eng.contrat().debut())?;
    }
    let indemnite = &droit::permanents::regles()?.conges_payes.indemnite_compensatrice.rubrique;
    Ok(Some(ApportDUnePaie {
        brut: p.brut,
        avant: p.conges_avant.clone(),
        presence: eng.periode_payee()?,
        contrat_debut: eng.contrat().debut(),
        numero: eng.numero.clone(),
        pris: conges_pris_de_la_paie(ctx.lu.catalogues()?, p)?,
        arret,
        paye_ses_conges: eng.lignes.iter().any(|l| l.rubrique() == indemnite),
    }))
}

/// CE QU'UNE PERIODE DE REFERENCE A FAIT GAGNER DE CONGES, a mesure que ses mois s'y ajoutent, compte de deux facons : au mois,
/// chaque mois de presence au prorata, et en semaines, quatre de service valant un mois (L3141-4). La plus favorable l'emporte,
/// et ne se lit que de la periode entiere (`jours`) : L3141-6 borne la perte a la duree de l'absence, que le compte au mois suit.
/// Les jours repris de l'ancien logiciel (`repris`) comptent dans les deux ; ses semaines de service ne se connaissent pas.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CongesGagnes {
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    repris: JoursOuvrables,
    /// Ceux de l'ancien logiciel compris.
    #[serde(with = "socle::grandeurs::ecrit::texte")]
    au_mois: JoursOuvrables,
    #[serde(serialize_with = "Duree::ecrite_en_jours", deserialize_with = "Duree::en_jours")]
    service: Duree<EnJours>,
}

impl CongesGagnes {
    fn repris(repris: JoursOuvrables) -> CongesGagnes {
        CongesGagnes { repris, au_mois: repris, service: Duree::NULLE }
    }

    /// Ceux d'un temps paye sans etre effectue : `jours` au mois, sur `periode`.
    pub(crate) fn sans_travail(jours: JoursOuvrables, periode: &Periode) -> CongesGagnes {
        CongesGagnes { repris: JoursOuvrables::ZERO, au_mois: jours, service: periode.duree() }
    }

    /// Ceux-ci et `autres`, de la meme periode.
    pub(crate) fn et(self, autres: CongesGagnes) -> CongesGagnes {
        CongesGagnes { repris: self.repris + autres.repris, au_mois: self.au_mois + autres.au_mois, service: self.service.plus(autres.service) }
    }

    /// Les jours qu'ils font, trente au plus.
    pub(crate) fn jours(self) -> R<JoursOuvrables> {
        plafonner(self.au_mois.max(self.repris + jours_par_quatre_semaines(self.service)?))
    }
}

/// CE QU'UNE PRESENCE FAIT GAGNER DE CONGES a un contrat commence le `debut` : ses jours, moins les suspensions qui n'en font
/// pas gagner (`imprevus::jours_de_conges_non_acquis`).
pub(crate) fn gagnes(imprevus: &crate::imprevus::ImprevusLus, cle: &IdSalarie, numero: Option<&crate::numeros::NumeroContrat>, debut: &Jour, presence: &Periode) -> R<CongesGagnes> {
    let (non_acquis, suspendus) = crate::imprevus::jours_de_conges_non_acquis(imprevus, cle, numero, debut, presence)?;
    Ok(CongesGagnes { repris: JoursOuvrables::ZERO, au_mois: (jours_acquis(presence)? - non_acquis).max(JoursOuvrables::ZERO), service: presence.duree().sans(suspendus) })
}

/// LE COMPTEUR AVANT UN MOIS, tel que la paie de ce mois l'ecrit pour le mois suivant (`etats::CONGES_AVANT`) : le
/// compteur tire des mois d'avant (`compteur`), le nombre de ses avis qui viennent du report de la periode
/// precedente (les premiers), le premier mois ou le salarie a la paie d'un contrat paye au mois, et la reprise de
/// l'ancien logiciel telle que la fiche la portait. Le mois suivant le reprend et n'y ajoute que ce mois-ci (`suivant`) :
/// il ne relit aucun mois d'avant.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Avant {
    pub compteur: CompteurConges,
    avis_du_report: usize,
    /// Le premier mois avant le sien ou le salarie a la paie d'un contrat paye au mois ; le solde le lit
    /// (`CompteDuContrat::sans_la_reprise`).
    pub(crate) premier: Option<Mois>,
    reprise: Option<droit::fiche::CongesReprise>,
    /// Le debut du premier contrat que ce compte tient (`CompteDuContrat`). Une paie ecrite sans lui comptait ensemble tous
    /// les contrats du salarie : le mois suivant ne reprend pas son etat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    service: Option<Jour>,
    /// Ce que la periode du compteur a fait gagner. Une paie ecrite sans lui n'en a que les jours : le mois suivant ne reprend
    /// pas son etat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gagnes: Option<CongesGagnes>,
}

/// La reprise des conges telle que la fiche du salarie la porte (`conges_reprise`), `None` sans elle : ce que l'etat
/// avant un mois a pris pour acquis.
fn reprise_ecrite(ctx: &Contexte, au: &AuMois, cle_salarie: &IdSalarie) -> R<Option<droit::fiche::CongesReprise>> {
    let fiche = ctx.fiche_de(cle_salarie)?;
    Ok(fiche.permanent.ouvrir(au).conges_reprise.dite().cloned())
}

/// L'ETAT DU COMPTE `compte` AVANT `mois` (`Avant`), a la date `a_la_date` de ce mois, tire des paies validees (ce qui n'est
/// pas valide n'est pas paye, et aucun mois ne se calcule) : celui que la paie du mois d'avant a ecrit, plus ce mois d'avant
/// (`suivant`, qui ne lit que lui) ; sans lui (le premier mois paye, un mois sans paie, une reprise changee depuis),
/// tire de chaque mois de la periode (`compteur`).
fn avant_le_mois(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, compte: &CompteDuContrat, a_la_date: &Jour, mois: Mois) -> R<Avant> {
    if periode_de_reference(a_la_date)?.debut().premier_du_mois() {
        let precedent = mois.premier_jour().veille()?.mois_civil();
        let v = crate::variables::panier(ctx, compagnie, &compte.cle, std::iter::once(precedent).collect());
        if let Some(a) = suivant(ctx, &v, compte, a_la_date, precedent)? {
            return Ok(a);
        }
    }
    // Les mois saisis de ce compte, du premier de son service a celui d'avant : aucun autre ne lui apporte rien.
    let depuis = compte.service().mois_civil();
    let saisis = if depuis < mois { compagnie.mois_saisis(Mois::du_jour(&ctx.aujourdhui))? } else { Vec::new() };
    let v = crate::variables::panier(ctx, compagnie, &compte.cle, saisis.into_iter().filter(|m| *m >= depuis && *m < mois).collect());
    compteur(ctx, &v, compte, a_la_date)
}

/// LE COMPTEUR TEL QUE LA PAIE DE `mois` LE TROUVE, ce que sa periode a fait gagner, et l'etat avant le mois (`avant_le_mois`,
/// qui ecrit toujours ce que la periode a fait gagner) : cet etat, plus la paie du CDD que ce contrat poursuit quand il a fini ce mois-ci (un CDD fini le 15, son CDI commence le 16) : ses jours gagnes et pris,
/// et son brut.
pub(crate) fn avant_la_paie(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, compte: &CompteDuContrat, a_la_date: &Jour, mois: Mois) -> R<(CompteurConges, CongesGagnes, Avant)> {
    let avant = avant_le_mois(ctx, compagnie, compte, a_la_date, mois)?;
    let mut cpt = avant.compteur.clone();
    let gagnes = avant.gagnes.ok_or_else(|| socle::refus!(socle::du_logiciel!("Le compteur de congés d'avant {} ne dit pas ce que sa période a fait gagner."), mois))?;
    let Some(cdd) = compte.cdd.filter(|c| c.fin().mois_civil() == mois) else { return Ok((cpt, gagnes, avant)) };
    let v = crate::variables::panier(ctx, compagnie, &compte.cle, std::iter::once(mois).collect());
    let siennes: Vec<ApportDUnePaie> = paies_du_mois(ctx, &v, compte, mois)?.into_iter().filter(|p| p.contrat_debut == cdd.debut()).collect();
    let mut tenue = Tenue { gagnes, pris: cpt.pris, brut: cpt.remuneration_periode, avis: Vec::new() };
    tenue.ajouter(v.imprevus(), compte, &cpt.periode, mois, &siennes, true)?;
    (cpt.acquis, cpt.pris, cpt.remuneration_periode) = (tenue.gagnes.jours()?, tenue.pris, tenue.brut);
    cpt.avertissements.extend(tenue.avis);
    Ok((cpt, tenue.gagnes, avant))
}

/// Ce qu'une periode de reference a acquis, vu prendre et paye, a mesure que ses mois s'y ajoutent,
/// et ce qu'il y a a en dire.
struct Tenue {
    gagnes: CongesGagnes,
    pris: JoursOuvrables,
    brut: Montant,
    avis: Vec<Avis>,
}

impl Tenue {
    /// Ce que la periode `p` tient de la reprise de l'ancien logiciel, avant tout mois produit ici.
    fn ouvrir(rep: Option<&Reprise>, p: &Periode) -> R<Tenue> {
        let mut t = Tenue { gagnes: CongesGagnes::repris(JoursOuvrables::ZERO), pris: JoursOuvrables::ZERO, brut: Montant::ZERO, avis: Vec::new() };
        let Some(r) = rep else { return Ok(t) };
        if p.contient(&r.date) {
            t.gagnes = CongesGagnes::repris(r.acquis);
            t.pris += r.pris;
            t.brut += r.remuneration_periode;
        } else if p.fin() == periode_de_reference(&r.date)?.debut().veille()? {
            t.brut += r.remuneration_report;
        }
        Ok(t)
    }

    /// Ce que les paies `paies` du compte `compte` en `mois` apportent a la periode `periode` : leur presence, leurs jours
    /// pris, et, avec `remuneration`, leur brut. Les suspensions se lisent dans les imprevus du salarie (`imprevus`).
    fn ajouter(
        &mut self, imprevus: &crate::imprevus::ImprevusLus, compte: &CompteDuContrat, periode: &Periode, mois: Mois, paies: &[ApportDUnePaie], remuneration: bool,
    ) -> R<()> {
        let rep = compte.reprise.as_ref();
        let mut present = false;
        for m in paies {
            // La presence du mois, bornee a la periode et a la reprise.
            let Some(mut presence) = m.presence.croise(periode) else { continue };
            if let Some(r) = rep {
                let Some(depuis_la_reprise) = PeriodeOuverte::du(r.date, None)?.croise(&presence) else { continue };
                presence = depuis_la_reprise;
            }
            present = true;
            self.gagnes = self.gagnes.et(gagnes(imprevus, &compte.cle, m.numero.as_ref(), &m.contrat_debut, &presence)?);
            self.pris += m.pris;
            if m.arret {
                self.avis.push(
                    Avis::avertir(dit!("Un arrêt de travail en {} : vérifiez les congés qu'il lui fait gagner.", mois), &textes()?.conges_pendant_un_arret)
                        .en_detail(detail!("Le compteur compte l'arrêt comme du temps de présence.")),
                );
            }
        }
        let fin_du_mois = mois.dernier_jour();
        let avant_la_reprise = rep.is_some_and(|r| fin_du_mois < r.date);
        // L'assiette du dixieme : le brut d'un mois ou il est present.
        if remuneration && present && !avant_la_reprise {
            self.brut = paies.iter().fold(self.brut, |a, p| a + p.brut);
        }
        Ok(())
    }
}

/// Ce qu'une periode de reference a acquis, et vu prendre. Sans `remuneration`, le brut n'est pas somme.
fn periode(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat, p: &Periode, remuneration: bool) -> R<Tenue> {
    let mut t = Tenue::ouvrir(compte.reprise.as_ref(), p)?;
    for (mois, paies) in mois_de_la_periode(ctx, v, compte, p)? {
        t.ajouter(v.imprevus(), compte, p, mois, &paies, remuneration)?;
    }
    Ok(t)
}

fn compteur(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat, a_la_date: &Jour) -> R<Avant> {
    let reference = periode_de_reference(a_la_date)?;
    let en_cours = periode(ctx, v, compte, &reference, true)?;
    let report = report(ctx, v, compte, &reference.debut())?;
    // Un jour du report se paie au dixieme de la periode ou il a ete acquis (`indemnite_des_jours`).
    let remuneration_report = match report.periode {
        Some(r) if report.reports > JoursOuvrables::ZERO => periode(ctx, v, compte, &r, true)?.brut,
        _ => Montant::ZERO,
    };
    let avis_du_report = report.avertissements.len();
    let mut avertissements = report.avertissements;
    avertissements.extend(en_cours.avis);
    let pris_sur_la_periode = pris_de_la_reprise(compte, &reference);
    Ok(Avant {
        compteur: CompteurConges {
            salarie: compte.salarie.clone(),
            periode: reference,
            acquis: en_cours.gagnes.jours()?,
            pris: en_cours.pris,
            remuneration_periode: en_cours.brut,
            reports: report.reports,
            avertissements,
            report: report.periode,
            acquis_report: report.acquis,
            remuneration_report,
            pris_sur_la_periode,
        },
        avis_du_report,
        premier: report.premier,
        reprise: compte.reprise_ecrite.clone(),
        service: Some(compte.service()),
        gagnes: Some(en_cours.gagnes),
    })
}

/// L'ETAT AVANT `mois` TIRE DE CELUI DU MOIS D'AVANT : l'etat que la paie du compte de `mois - 1` a ecrit (avant
/// `mois - 1`), plus ce que les paies validees de `mois - 1` apportent, comme `compteur` l'aurait tire de tous les mois :
/// dans la meme periode de reference, le mois d'avant s'ajoute a la periode ; au passage d'une periode, la periode qui
/// finit fait son report (le pas que `report` ferait pour elle) et la nouvelle s'ouvre. `None` : rien a reprendre (le
/// mois d'avant n'a pas d'etat ecrit pour ce compte, ou la reprise de la fiche a change depuis), ou une periode de
/// reference qui ne commence pas un premier du mois.
fn suivant(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat, a_la_date: &Jour, precedent: Mois) -> R<Option<Avant>> {
    let reference = periode_de_reference(a_la_date)?;
    let paies = paies_du_mois(ctx, v, compte, precedent)?;
    // Un CDD et le CDI qui le poursuit dans le meme mois : l'etat est celui du CDD, dont le compte commence le premier.
    let Some(a) = paies.iter().min_by_key(|p| p.contrat_debut).and_then(|p| p.avant.clone()) else { return Ok(None) };
    let deja_paye = paies.iter().any(|p| p.paye_ses_conges);
    if deja_paye || a.service != Some(compte.service()) || a.reprise != compte.reprise_ecrite {
        return Ok(None);
    }
    let Some(gagnes) = a.gagnes else { return Ok(None) };
    let rep = compte.reprise.as_ref();
    let c = a.compteur;
    if a.avis_du_report > c.avertissements.len() {
        return Err(socle::echec::cle("Le compteur de congés du mois d'avant ne se relit pas : revalider l'engagement de ce mois.", "avis_du_report"));
    }
    let q = c.periode;
    let mut tenue = Tenue { gagnes, pris: c.pris, brut: c.remuneration_periode, avis: c.avertissements[a.avis_du_report..].to_vec() };
    tenue.ajouter(v.imprevus(), compte, &q, precedent, &paies, true)?;
    let mut avis_du_report = c.avertissements[..a.avis_du_report].to_vec();
    let premier = a.premier.or(Some(precedent));
    if rep.is_none() && a.premier.is_none() {
        if let Some(avant) = compte.commence_avant(precedent) {
            avis_du_report.push(avis_commence_avant(&avant, precedent)?);
        }
    }
    let fini = |tenue: Tenue, reports, report: Option<Periode>, acquis_report, remuneration_report, pris_sur_la_periode, avis_du_report: Vec<Avis>| -> R<Avant> {
        let n = avis_du_report.len();
        let mut avertissements = avis_du_report;
        avertissements.extend(tenue.avis);
        Ok(Avant {
            compteur: CompteurConges {
                salarie: compte.salarie.clone(),
                periode: reference,
                acquis: tenue.gagnes.jours()?,
                pris: tenue.pris,
                remuneration_periode: tenue.brut,
                reports,
                avertissements,
                report,
                acquis_report,
                remuneration_report,
                pris_sur_la_periode,
            },
            avis_du_report: n,
            premier: premier.clone(),
            reprise: a.reprise.clone(),
            service: a.service,
            gagnes: Some(tenue.gagnes),
        })
    };
    if q == reference {
        return fini(tenue, c.reports, c.report, c.acquis_report, c.remuneration_report, c.pris_sur_la_periode, avis_du_report).map(Some);
    }
    if q.fin().lendemain()? != reference.debut() {
        return Ok(None);
    }
    // La periode qui finit fait son report, si `report` la parcourt : depuis la periode de la reprise, ou depuis celle
    // du premier mois paye.
    let parcourue = match rep {
        Some(r) => periode_de_reference(&r.date)?.debut() < reference.debut(),
        None => premier.is_some(),
    };
    let (mut reste, mut acquis_report, mut report) = (c.reports, c.acquis_report, c.report);
    if parcourue {
        // L3141-7 : la periode qui se clot donne sa duree de conge, a l'entier superieur.
        let acquis_total = duree_du_conge(tenue.gagnes.jours()?)?;
        let (apres, perdu) = clore(reste, acquis_total, tenue.pris, c.pris_sur_la_periode);
        if perdu > JoursOuvrables::ZERO {
            avis_du_report.push(avis_perdu(perdu, &q)?);
        }
        reste = apres;
        acquis_report = acquis_total;
        report = Some(q);
    }
    // Un jour du report se paie au dixieme de la periode ou il a ete acquis (`indemnite_des_jours`).
    let remuneration_report = match report {
        Some(_) if reste > JoursOuvrables::ZERO && parcourue => tenue.brut,
        Some(_) if reste > JoursOuvrables::ZERO => c.remuneration_report,
        _ => Montant::ZERO,
    };
    let ouverte = Tenue::ouvrir(rep, &reference)?;
    let pris_sur_la_periode = pris_de_la_reprise(compte, &reference);
    fini(ouverte, reste, report, acquis_report, remuneration_report, pris_sur_la_periode, avis_du_report).map(Some)
}

/// L'avis d'un service commence avant le premier mois que ce logiciel a paye.
fn avis_commence_avant(avant: &Jour, premier: Mois) -> R<Avis> {
    let regles = droit::permanents::regles()?;
    let acquisition = &regles.conges_payes.acquisition.source;
    Ok(Avis::avertir(dit!("Ses congés gagnés avant {} ne sont pas comptés : recopiez-les sur sa fiche ({}), « Congés payés à la reprise ».", premier, droit::page!(Salaries)), acquisition)
        .en_detail(detail!("Son travail a commencé le {}, avant le premier mois payé ici. Ils se lisent sur le dernier bulletin de l'ancien logiciel.", avant.jj_mm_aaaa())))
}

/// L'avis des jours d'une periode de prise qui finit sans avoir ete pris.
fn avis_perdu(perdu: JoursOuvrables, p: &Periode) -> R<Avis> {
    Ok(Avis::avertir(dit!("{} de congés non pris au {} : le compte repart sans eux.", en_jours(perdu), p.fin().jj_mm_aaaa()), &textes()?.conges_non_pris)
        .en_detail(detail!("Ils étaient acquis avant le {}. Si une maladie ou un accord les reporte, ajoutez-les à la main.", p.debut().jj_mm_aaaa())))
}

/// LA PERIODE QUI SE CLOT FAIT SON REPORT : les jours `pris` sur elle (moins ceux que la reprise `deja` y imputait)
/// consomment d'abord le `reste` de la periode d'avant, puis, par anticipation, les `acquis` de celle qui se clot ; ce
/// qui reste du report d'avant est perdu, et un reste negatif (une avance deja prise) s'impute sur ce qu'elle vient
/// d'acquerir. Rend le report de la periode qui se clot, et les jours perdus.
fn clore(reste: JoursOuvrables, acquis: JoursOuvrables, pris: JoursOuvrables, deja: JoursOuvrables) -> (JoursOuvrables, JoursOuvrables) {
    let (pris, acquis) = (pris - deja, acquis - deja);
    let sur_reste = pris.min(reste.max(JoursOuvrables::ZERO));
    let perdu = reste.max(JoursOuvrables::ZERO) - sur_reste;
    (acquis - (pris - sur_reste) + reste.min(JoursOuvrables::ZERO), perdu)
}

fn pris_de_la_reprise(compte: &CompteDuContrat, p: &Periode) -> JoursOuvrables {
    // Les jours pris que la reprise recopie, quand elle tombe dans la periode.
    compte.reprise.iter().filter(|r| p.contient(&r.date)).map(|r| r.pris).sum()
}

/// Le report de la periode precedente, periode par periode depuis le premier
/// mois produit : un jour pris consomme d'abord ce qui reste de la periode
/// precedente, puis, par anticipation, la periode en cours.
struct Report {
    reports: JoursOuvrables,
    acquis: JoursOuvrables,
    periode: Option<Periode>,
    avertissements: Vec<Avis>,
    /// Le premier mois ou le salarie a la paie d'un contrat paye au mois (`premier_mois`).
    premier: Option<Mois>,
}

fn report(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat, debut_courant: &Jour) -> R<Report> {
    let vide = Report { reports: JoursOuvrables::ZERO, acquis: JoursOuvrables::ZERO, periode: None, avertissements: vec![], premier: None };
    let premier = premier_mois(ctx, v, compte)?;
    let mut out = Report { avertissements: vec![], ..vide };
    let mut avert = Vec::new();
    let (mut p, mut reste);
    if let Some(r) = &compte.reprise {
        // La reprise : le dernier bulletin de l'ancien logiciel, son reste
        // N-1, et la periode N-1 elle-meme.
        p = periode_de_reference(&r.date)?;
        reste = r.report;
        let avant_fin = p.debut().veille()?;
        let avant_debut = periode_de_reference(&avant_fin)?.debut();
        out.acquis = r.acquis_report;
        out.periode = Some(Periode::du_au(avant_debut, avant_fin)?);
        if reste > JoursOuvrables::ZERO && r.remuneration_report.est_nul() {
            let regles = droit::permanents::regles()?;
            let indemnisation = &regles.conges_payes.indemnisation.source;
            avert.push(
                Avis::info(dit!("{} de congés repris sans le brut de leur période : ils se paient au maintien de salaire.", en_jours(reste)), indemnisation)
                    .en_detail(detail!("Pour les comparer au dixième, saisissez ce brut sur sa fiche ({}), « Congés payés à la reprise ».", droit::page!(Salaries))),
            );
        }
    } else if let Some(premier) = premier {
        p = periode_de_reference(&premier.premier_jour())?;
        reste = JoursOuvrables::ZERO;
        if let Some(avant) = compte.commence_avant(premier) {
            avert.push(avis_commence_avant(&avant, premier)?);
        }
    } else {
        return Ok(Report { avertissements: vec![], premier, ..out });
    }
    while p.debut() < *debut_courant {
        let tenue = periode(ctx, v, compte, &p, false)?;
        // Les jours deja pris par l'ancien logiciel sur SA periode N sont imputes sur N, pas sur le report.
        let deja = pris_de_la_reprise(compte, &p);
        // L3141-7 : la periode close donne sa duree de conge, a l'entier superieur.
        let acquis_total = duree_du_conge(tenue.gagnes.jours()?)?;
        let (apres, perdu) = clore(reste, acquis_total, tenue.pris, deja);
        if perdu > JoursOuvrables::ZERO {
            avert.push(avis_perdu(perdu, &p)?);
        }
        reste = apres;
        out.acquis = acquis_total;
        out.periode = Some(p);
        let suivant = p.fin().lendemain()?;
        p = periode_de_reference(&suivant)?;
    }
    out.reports = reste;
    out.avertissements = avert;
    out.premier = premier;
    Ok(out)
}

/// Le solde de conges repris de l'ancien logiciel (fiche `conges_reprise`).
#[derive(Debug, Clone)]
pub struct Reprise {
    pub date: Jour,
    pub report: JoursOuvrables,
    pub acquis_report: JoursOuvrables,
    pub acquis: JoursOuvrables,
    pub pris: JoursOuvrables,
    pub remuneration_report: Montant,
    pub remuneration_periode: Montant,
}

/// Le solde repris de l'ancien logiciel, ou `None` (la fiche n'en dit pas, ou ne dit pas sa date). Datee, la reprise dit
/// chacun de ses nombres (0 s'il n'y en a pas).
fn reprise_lue(r: &droit::fiche::CongesReprise) -> R<Option<Reprise>> {
    let Some(date) = r.date.dite().copied() else { return Ok(None) };
    fn nombre<G: socle::grandeurs::Grandeur>(c: &Option<G>, cle: &str, date: &Jour) -> R<G> {
        c.dite().copied().ok_or_else(|| {
            socle::echec::cle(
                socle::mots!("La reprise des congés du {} ne dit pas tous ses nombres : écrire chacun sur la fiche du salarié ({}), 0 s'il n'y en a pas.", date.jj_mm_aaaa(), droit::page!(Salaries)),
                cle,
            )
        })
    }
    Ok(Some(Reprise {
        date,
        report: nombre(&r.report, "conges_reprise.report", &date)?,
        acquis_report: nombre(&r.acquis_report, "conges_reprise.acquis_report", &date)?,
        acquis: nombre(&r.acquis, "conges_reprise.acquis", &date)?,
        pris: nombre(&r.pris, "conges_reprise.pris", &date)?,
        remuneration_report: nombre(&r.remuneration_report, "conges_reprise.remuneration_report", &date)?,
        remuneration_periode: nombre(&r.remuneration_periode, "conges_reprise.remuneration_periode", &date)?,
    }))
}

/// Le premier mois ou le compte `compte` a une paie validee. Les mois du panier `v` se parcourent du plus ancien : on s'arrete au
/// premier, sans lire ceux d'apres.
fn premier_mois(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat) -> R<Option<Mois>> {
    for mois in v.mois_du_passe() {
        if !paies_du_mois(ctx, v, compte, mois)?.is_empty() {
            return Ok(Some(mois));
        }
    }
    Ok(None)
}

/// Les mois qui croisent la periode, du plus ancien au plus recent, avec ce que les paies validees du compte `compte`
/// y apportent (`paies_du_mois`), parmi les mois du panier `v` : un contrat paye au mois a une paie dans chacun de ses mois.
fn mois_de_la_periode(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat, p: &Periode) -> R<Vec<(Mois, Vec<ApportDUnePaie>)>> {
    let mut out = Vec::new();
    let lus: Vec<Mois> = v.mois_du_passe().collect();
    for m in p.mois() {
        if !lus.contains(&m) {
            continue;
        }
        let paies = paies_du_mois(ctx, v, compte, m)?;
        out.push((m, paies));
    }
    Ok(out)
}

/// Ce que les paies validees du compte `compte` en `mois` apportent (`VariablesDUnePaie::validees`, `lue`).
fn paies_du_mois(ctx: &Contexte, v: &VariablesDUnePaie, compte: &CompteDuContrat, mois: Mois) -> R<Vec<ApportDUnePaie>> {
    let mut siennes = Vec::new();
    for p in v.validees(mois)?.iter() {
        siennes.extend(lue(ctx, v.imprevus(), mois, p)?.filter(|a| compte.tient(a)));
    }
    Ok(siennes)
}

/// La cle `cle`, quand une fiche la porte ; refus sinon.
fn cle_de_fiche(ctx: &Contexte, cle: &IdSalarie) -> R<IdSalarie> {
    Ok(ctx.fiche_de(cle)?.id)
}

/// LE BRUT VERSE AU SALARIE DE `v` EN `mois` : la somme des bruts de ses paies validees et reprises
/// (`VariablesDUnePaie::versees`) ; `None` : une paie reprise de ce mois ne dit pas son brut (`importe::PaieVersee::brut`),
/// et rien ne le remplace. Aucune paie, `Some(0)` : le lecteur qui distingue un mois sans paie d'un mois paye zero lit
/// `versees`.
pub(crate) fn brut_verse(v: &VariablesDUnePaie, mois: Mois) -> R<Option<Montant>> {
    Ok(v.versees(mois)?.iter().map(PaieAnterieure::brut).sum())
}

/// Ce que dit un calcul qui lit le brut d'un mois qu'une paie importee ne dit pas (`brut_verse`).
pub(crate) fn brut_non_dit(mois: Mois) -> String {
    format!(
        "la paie reprise de l'ancien logiciel en {} ne dit pas son brut : importer le bulletin de ce mois-là",
        mois.libelle(socle::mois::Graphie::Accentuee)
    )
}

/// La deduction forfaitaire specifique deja retenue pour un salarie dans les mois de la meme annee civile, strictement
/// avant `mois` (AAAA-MM) (`calcul::dfs_deja_deduite` ; arrete du 4 septembre 2025, art. 9 : << dans la limite de 7 600
/// euros par annee civile >>, `atelier/reference/sources/dfs/`) : celle de chaque paie validee ; une paie reprise ne la
/// porte pas (l'import n'en garde rien, `importe::PaieVersee`) : la reprise des cumuls de la fiche la dit
/// (`CumulsReprise::deduction_forfaitaire`), sinon le cumul refuse.
pub(crate) fn dfs_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<Montant> {
    let textes = droit::avis::textes()?;
    let de = |p: &VerseeDansLAnnee| -> R<Option<Montant>> {
        Ok(match p {
            VerseeDansLAnnee::Validee(a) => Some(a.deduction_forfaitaire),
            VerseeDansLAnnee::Reprise(_) => None,
        })
    };
    let cumul = Cumul {
        qui: "Déduction forfaitaire spécifique",
        regle: "Le plafond par année civile",
        texte: &textes.deduction_par_annee,
        manque: "la déduction forfaitaire spécifique qu'elle a retenue",
        case: droit::fiche::CaseCumulsReprise::DeductionForfaitaire,
    };
    cumul_de_l_annee(ctx, mois, &civils(mois), v, Montant::ZERO, de, |r| r.deduction_forfaitaire, &cumul)
}

/// CE QUE LA COMPAGNIE A PRIS EN CHARGE DES TRAJETS DU SALARIE DE `v` DANS LES MOIS DE L'ANNEE CIVILE, strictement avant
/// `mois`, pour la limite du forfait mobilites durables (`crate::forfait_mobilites_au_dela` ; CGI art. 81, 19° ter, b :
/// « dans la limite globale de 600 € par an ») : la part du forfait restee hors assiette et la prise en charge obligatoire
/// de l'abonnement (sa ligne ; la facultative a la sienne, `crate::abonnement_au_dela`), sur chaque paie
/// versee (`VariablesDUnePaie::versees_dans_l_annee`). Une paie validee les porte dans son apport a l'annee (`annee::ApportALAnnee`) ; une paie reprise d'un ancien logiciel,
/// en lignes de son bulletin que l'import rattache a ces rubriques (`importe::LigneImprimee::rubrique`) : sans bulletin,
/// elle ne dit pas ce qu'elle a verse, et le calcul refuse en nommant son mois. Un mois sans paie n'a rien pris en charge.
pub(crate) fn transports_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<crate::TransportsDeLAnnee> {
    let cle = &cle_de_fiche(ctx, v.salarie())?;
    let mut annee = crate::TransportsDeLAnnee::RIEN;
    for m in mois.annee().les_mois().into_iter().filter(|m| *m < mois) {
        let paies = v.versees_dans_l_annee(m).map_err(|e| {
            e.reformuler(|e| format!(
                "Forfait mobilités durables de {} : les paies {} ne se lisent pas ({}). Rien n'est calculé.",
                cle,
                socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee)),
                e
            ))
        })?;
        let regles = ctx.lu.regles()?;
        for p in &paies {
            let r = match p {
                VerseeDansLAnnee::Validee(a) => {
                    annee.ajouter(crate::TransportsDeLAnnee { forfait: a.forfait_mobilites, abonnement: a.abonnement });
                    continue;
                }
                VerseeDansLAnnee::Reprise(r) => r,
            };
            if r.paie.bulletin.is_none() {
                return Err(socle::refus!(
                    "Forfait mobilités durables de {} : la paie reprise de l'ancien logiciel en {} n'a pas son \
bulletin : importez le bulletin de ce mois-là. Rien n'est calculé.",
                    cle,
                    m.libelle(socle::mois::Graphie::Accentuee)
                ));
            }
            let de = |code: &droit::catalogue::RegleDeRubrique| -> R<Montant> {
                let mut total = Montant::ZERO;
                for l in r.paie.lignes.iter().filter(|l| l.rubrique.as_ref().is_some_and(|c| regles.de(c) == *code)) {
                    total += l.montant.ok_or_else(|| socle::fichiers::absent("montant"))?;
                }
                Ok(total)
            };
            annee.ajouter(crate::TransportsDeLAnnee { forfait: de(&crate::FORFAIT_MOBILITES)?, abonnement: de(&crate::ABONNEMENT_TRANSPORT)? });
        }
    }
    Ok(annee)
}

/// LES KILOMETRES QUE LA COMPAGNIE A DEJA PAYES AU SALARIE DE `v` EN INDEMNITE KILOMETRIQUE DANS LES MOIS DE L'ANNEE
/// CIVILE, strictement avant `mois` (`crate::kilometres_au_bareme` : le bareme se lit sur « la distance annuelle
/// parcourue à titre professionnel », `atelier/reference/sources/impots-bareme-kilometrique/`), sur chaque paie versee
/// (`VariablesDUnePaie::versees_dans_l_annee`), comme `transports_des_mois_anterieurs`, chacun avec le vehicule que la fiche du salarie dit au jour
/// de sa ligne (`droit::kilometrique::KilometresDeLAnnee`) : une paie validee par les kilometres des lignes de son
/// engagement, au premier jour de chacune, sinon au dernier du mois (comme `crate::kilometres_au_bareme`) ; une paie
/// reprise d'un ancien logiciel par ceux des lignes de son bulletin que l'import rattache a la rubrique, au dernier jour
/// de son mois : une ligne de bulletin repris ne dit pas ses jours. Ce qui manque refuse en disant quoi
/// faire et en nommant le mois (`Classe::Manque` : seul le calcul de l'indemnite en a besoin) : une paie reprise sans son
/// bulletin ne dit pas ce qu'elle a verse (importer le bulletin de ce mois-la) ; une ligne de bulletin qui n'imprime pas
/// ses kilometres ; une fiche qui ne dit pas le vehicule au jour d'une ligne payee. Un mois sans paie n'en a paye aucun.
pub(crate) fn kilometres_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<droit::kilometrique::KilometresDeLAnnee> {
    let cle = &cle_de_fiche(ctx, v.salarie())?;
    let mut annee = droit::kilometrique::KilometresDeLAnnee::default();
    let manque = |phrase: String| socle::echec::erreur(socle::echec::Classe::Manque, phrase);
    let le_mois = |m: Mois| m.libelle(socle::mois::Graphie::Accentuee);
    let vehicule_au = |jour: Jour, m: Mois| vehicule_d_une_ligne_payee(ctx, cle, &cle.to_string(), jour, m);
    let regles = ctx.lu.regles()?;
    let kilometrique = |c: &droit::catalogue::CodeDeRubrique| regles.de(c) == crate::INDEMNITE_KILOMETRIQUE;
    for m in mois.annee().les_mois().into_iter().filter(|m| *m < mois) {
        let paies = v.versees_dans_l_annee(m).map_err(|e| {
            e.reformuler(|e| format!(
                "Indemnité kilométrique de {} : les paies {} ne se lisent pas ({}). Rien n'est calculé.",
                cle,
                socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee)),
                e
            ))
        })?;
        for p in &paies {
            match p {
                VerseeDansLAnnee::Validee(a) => {
                    for k in &a.kilometres {
                        annee.ajouter(vehicule_au(k.jour, m)?, k.kilometres);
                    }
                }
                VerseeDansLAnnee::Reprise(r) => {
                    if r.paie.bulletin.is_none() {
                        return Err(manque(format!(
                            "{} : la paie reprise de votre ancien logiciel en {} n'a pas son bulletin, et l'indemnité \
kilométrique se compte sur toute l'année : importez le bulletin de ce mois-là.",
                            cle,
                            le_mois(m)
                        )));
                    }
                    for l in r.paie.lignes.iter().filter(|l| l.rubrique.as_ref().is_some_and(kilometrique)) {
                        let km = match l.paiement.and_then(crate::ligne::PaiementDeLigne::quantite) {
                            Some(crate::ligne::QuantiteDeLigne::Unites(u)) => socle::grandeurs::Kilometres::d_une_ligne(u),
                            _ => {
                                return Err(manque(format!(
                                    "{} : le bulletin de {} de votre ancien logiciel paie une indemnité kilométrique sans \
dire ses kilomètres : le logiciel ne sait pas combien l'année en compte déjà.",
                                    cle,
                                    le_mois(m)
                                )))
                            }
                        };
                        annee.ajouter(vehicule_au(m.dernier_jour(), m)?, km);
                    }
                }
            }
        }
    }
    Ok(annee)
}

/// LE VEHICULE D'UNE INDEMNITE KILOMETRIQUE DEJA PAYEE, le `jour` de sa ligne, dans la paie de `m` (`qui` : le salarie
/// `cle` tel que la phrase le nomme) : celui que la fiche du salarie dit ce jour-la. Ses kilometres comptent pour les
/// lignes qui suivent (`droit::kilometrique::KilometresDeLAnnee`). Une fiche datee d'apres ne le dit pas : le refus
/// (`Classe::Manque`) dit la date de la modification a faire.
pub(crate) fn vehicule_d_une_ligne_payee(ctx: &Contexte, cle: &IdSalarie, qui: &str, jour: Jour, m: Mois) -> R<droit::kilometrique::Vehicule> {
    let fiche = ctx.salarie_au(cle, &jour)?;
    droit::kilometrique::Vehicule::de_la_fiche(&fiche.champs, cle, &ctx.nomme(cle)).map_err(|e| {
        e.reformuler(|phrase| {
            format!(
                "{} : indemnité kilométrique payée en {} (le {}). {} Datez la modification du {} ou d'avant.",
                qui,
                m.libelle(socle::mois::Graphie::Accentuee),
                jour.jj_mm_aaaa(),
                phrase,
                jour.jj_mm_aaaa()
            )
        })
    })
}

/// CE QUI PRECEDE LA PAIE DE `mois` DANS L'ANNEE CIVILE, POUR LA REGULARISATION DU PLAFOND (`droit::plafond::
/// AnneeAnterieure`, CSS R. 242-2, II) : les paies validees du salarie de `v` des mois de la meme annee, strictement avant
/// `mois`, tous contrats confondus (BOSS, assiette generale, § 1230 : « y compris au titre de plusieurs contrats,
/// successifs ou non »), chacune pour ce qu'elle a applique dans les assiettes qu'elle porte (`calcul::ajouter_a_l_annee` ;
/// celle d'un artiste n'y entre pas). Se lisent celles qui se regularisent (`VariablesDUnePaie::regularisees`), un
/// technicien intermittent et un salarie au mois faisant masse : une paie qui se regularise et ne se lit pas refuse, le
/// plafond se regularise sur toute l'annee ; une paie d'artiste n'y entre pas et son refus ne ferme rien. Les
/// versements de rappels valides des contrats finis du salarie s'y lisent avec elles, par la meme lecture notee.
///
/// LES PAIES REPRISES D'UN ANCIEN LOGICIEL Y ENTRENT (`masse_des_reprises`) : R. 242-2, II fait masse des sommes dues depuis « le
/// premier jour de l'annee ou le jour de l'embauche ». Une paie de l'ancien logiciel que la comparaison refait n'en compte
/// aucune (`VariablesDUnePaie::refait_une_reprise`).
pub(crate) fn plafonds_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<droit::plafond::AnneeAnterieure> {
    let textes = droit::avis::textes()?;
    let mut annee = droit::plafond::AnneeAnterieure::debut();
    let cle = cle_de_fiche(ctx, v.salarie())?;
    for m in mois.annee().les_mois().into_iter().filter(|m| *m < mois) {
        // Les paies validees qui se regularisent, de tout contrat, choisies sur le statut de leur paie : une paie
        // d'artiste (BOSS § 1250) n'y entre pas et son refus ne ferme rien (`VariablesDUnePaie::regularisees`). Une paie qui se regularise et ne se calcule pas refuse : la regularisation a besoin
        // de sa valeur.
        let paies = v.masse_du_plafond(m).map_err(|e| {
            e.reformuler(|e| format!(
                "Régularisation du plafond de {} : les paies de {} ne se lisent pas ({}). Le plafond se régularise sur \
toute l'année.",
                cle, m, e
            ))
            .selon(&textes.plafond_sur_l_annee)
        })?;
        for apport in &paies {
            annee.joindre(apport);
        }
    }
    if !v.refait_une_reprise() {
        annee.joindre(&masse_des_reprises(ctx, v, mois)?.annee);
    }
    Ok(annee)
}

/// CE QUE LES PAIES REPRISES D'UN ANCIEN LOGICIEL AJOUTENT A LA MASSE DU PLAFOND avant un mois (`masse_des_reprises`), et les mois
/// dont les pieces ne disent pas assez pour y entrer (`muets`), que la paie dit (`calcul::mois_hors_du_plafond_de_l_annee`).
pub(crate) struct MasseDesReprises {
    annee: droit::plafond::AnneeAnterieure,
    pub(crate) muets: Vec<Mois>,
}

/// LA MASSE DES PAIES REPRISES DU SALARIE DE `v` AVANT `mois`, DANS SON ANNEE CIVILE. La reprise des cumuls de sa fiche
/// (`droit::fiche::CumulsReprise`), datee de cette annee, la dit pour les mois d'avant sa date quand elle porte les deux
/// chiffres, les salaires et les plafonds. Sinon, et pour les mois d'apres, chaque paie reprise entre pour ce que ses pieces disent
/// (`dans_la_masse`). Le tout se somme avant de se comparer au plafond (`somme_des_reprises`) : R. 242-2, II compare des masses.
pub(crate) fn masse_des_reprises(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<MasseDesReprises> {
    use droit::plafond::{AnneeAnterieure, PorteesParLaPaie, RemunerationsRegularisees};
    let mut out = MasseDesReprises { annee: AnneeAnterieure::debut(), muets: Vec::new() };
    let mut reprises = Vec::new();
    for m in civils(mois) {
        reprises.extend(v.reprises(m)?.into_iter().map(|r| (m, r)));
    }
    let dits = CumulsDeLaReprise::du_salarie(ctx, v, mois)?.dates().and_then(|(date, c)| Some((date, c.remuneration?, c.plafonds?, c.deduction_forfaitaire)));
    let avant_la_date = |m: Mois| dits.is_some_and(|(date, ..)| m < date.mois_civil());
    let mut comptees = Vec::new();
    if let Some((_, brut, plafond, deduction)) = dits {
        // Des cumuls de contrats a l'engagement seuls n'entrent que dans les assiettes de la securite sociale, comme chacune de
        // leurs paies.
        let mut au_mois = false;
        for (_, r) in reprises.iter().filter(|(m, _)| avant_la_date(*m)) {
            au_mois |= match r.nature {
                Some(n) => n.proprietes()?.au_mois().is_some(),
                None => true,
            };
        }
        let portees = if au_mois { PorteesParLaPaie::Toutes } else { PorteesParLaPaie::SecuriteSociale };
        // La deduction forfaitaire deja pratiquee, que la meme reprise dit, sort de la base des cotisations.
        let cotisations = brut - deduction.into_iter().sum::<Montant>();
        comptees.push(RepriseComptee {
            portees,
            remunerations: RemunerationsRegularisees { cotisations, brut },
            t1: cotisations.min(plafond),
            plafond,
            plafond_entier: plafond,
        });
    }
    for (m, r) in reprises.iter().filter(|(m, _)| !avant_la_date(*m)) {
        match dans_la_masse(ctx, *m, r)? {
            DansLaMasse::Comptee(c) => comptees.push(c),
            DansLaMasse::NeSeRegularisePas => {}
            DansLaMasse::Muette => out.muets.push(*m),
        }
    }
    out.muets.dedup();
    for portees in [PorteesParLaPaie::Toutes, PorteesParLaPaie::SecuriteSociale] {
        let des_memes: Vec<&RepriseComptee> = comptees.iter().filter(|c| c.portees == portees).collect();
        if !des_memes.is_empty() {
            out.annee.joindre(&somme_des_reprises(portees, &des_memes, out.muets.is_empty()));
        }
    }
    Ok(out)
}

/// CE QU'UNE PAIE REPRISE COMPTE DANS LA MASSE DU PLAFOND (`dans_la_masse`) : les assiettes qu'elle porte, sa remuneration, sa
/// tranche 1, son plafond aux jours et a la duree de son contrat, et le meme sans la correction du temps partiel.
struct RepriseComptee {
    portees: droit::plafond::PorteesParLaPaie,
    remunerations: droit::plafond::RemunerationsRegularisees,
    t1: Montant,
    plafond: Montant,
    plafond_entier: Montant,
}

/// LA SOMME DES PAIES REPRISES `paies`, qui portent toutes les assiettes `portees`. La tranche 1 de l'annee est le plus petit de
/// deux sommes, les remunerations et les plafonds (CSS R. 242-2, II ; BOSS, assiette generale, § 1220) :
/// - sous les remunerations, c'est donc la somme des plafonds, telle que l'ancien logiciel l'a comptee, ses absences comprises ;
///   `toutes` : aucun mois ne manque, sans quoi elle ne le dit pas ;
/// - au-dela de la somme des plafonds corriges du temps partiel, elle dit qu'il ne les a pas corriges.
fn somme_des_reprises(portees: droit::plafond::PorteesParLaPaie, paies: &[&RepriseComptee], toutes: bool) -> droit::plafond::AnneeAnterieure {
    let somme = |de: fn(&RepriseComptee) -> Montant| paies.iter().map(|c| de(c)).sum::<Montant>();
    let remunerations = droit::plafond::RemunerationsRegularisees { cotisations: somme(|c| c.remunerations.cotisations), brut: somme(|c| c.remunerations.brut) };
    let (t1, corriges) = (somme(|c| c.t1), somme(|c| c.plafond));
    let plafond = if toutes && t1 < remunerations.cotisations {
        t1
    } else if t1 > corriges {
        somme(|c| c.plafond_entier).max(t1)
    } else {
        corriges
    };
    let mut annee = droit::plafond::AnneeAnterieure::debut();
    annee.ajouter(portees, remunerations, plafond, droit::plafond::Regularisees::d_un_ancien_logiciel(remunerations, t1));
    annee
}

/// UNE PAIE REPRISE DANS LA MASSE DU PLAFOND : ce qu'elle y ajoute ; rien, si elle est d'un artiste ou d'un stagiaire ; ou ses pieces
/// ne le disent pas.
enum DansLaMasse {
    Comptee(RepriseComptee),
    NeSeRegularisePas,
    Muette,
}

/// CE QUE LA PAIE REPRISE `r` DE `m` AJOUTE A LA MASSE DU PLAFOND : sa base deplafonnee et sa tranche 1, telles que sa DSN les
/// declare (S21.G00.78, 03 et 02), sous le plafond que la regle donne a ses jours et a sa duree du travail
/// (`droit::plafond::plafond_de_la_periode`). Un bulletin sans DSN dit son brut, sa tranche 1 quand il tient sous le plafond.
/// Un contrat au mois dont les pieces ne disent pas le statut est compte : la paie qui le lit n'est pas d'un artiste
/// (`droit::plafond::se_regularise`) ; un contrat a l'engagement, non : son statut change d'un contrat a l'autre.
fn dans_la_masse(ctx: &Contexte, m: Mois, r: &crate::importe::PaieReprise) -> R<DansLaMasse> {
    use droit::base_assujettie::BaseAssujettie;
    use droit::natures::QuotiteDuContrat;
    let p = &r.paie;
    let (Some(nature), Some(contrat), Some(brut)) = (r.nature, r.contrat, p.brut_lu()) else { return Ok(DansLaMasse::Muette) };
    let nat = nature.proprietes()?;
    let statut = p.emploi_des_pieces()?.and_then(|e| e.statut);
    if nat.stage() || statut == Some(droit::fiche::Statut::Artiste) {
        return Ok(DansLaMasse::NeSeRegularisePas);
    }
    let Some(periode) = contrat.croise(&Periode::du_mois(m)) else { return Ok(DansLaMasse::Muette) };
    let (portees, temps_partiel) = match nat.au_mois() {
        None if statut.is_none() => return Ok(DansLaMasse::Muette),
        None => (droit::plafond::PorteesParLaPaie::SecuriteSociale, None),
        Some(au_mois) => {
            let duree = match (p.quotite, p.duree_du_travail) {
                (Some(QuotiteDuContrat::Heures(h)), _) => h,
                (None, Some(h)) => droit::natures::heures_d_une_piece(h),
                _ => return Ok(DansLaMasse::Muette),
            };
            let legale = nat.quotite_reference_defaut().ok_or_else(|| socle::echec::livree(&droit::natures::BASE, &format!("{}.quotite_reference_defaut", nat.libelle)))?;
            let entier = ctx.entreprise.permanent.ouvrir(&au_mois).plafond_temps_partiel.dite() == Some(&droit::fiche::PlafondTempsPartiel::Entier);
            (droit::plafond::PorteesParLaPaie::Toutes, (duree < legale && !entier).then_some((duree * NombreDeMois::UN, legale * NombreDeMois::UN)))
        }
    };
    let plafond_sous = |temps_partiel| droit::plafond::plafond_de_la_periode(&periode, &droit::plafond::JoursSansRemuneration::aucun(), temps_partiel, &|a| ctx.plafond_securite_sociale(a));
    let (plafond, plafond_entier) = (plafond_sous(temps_partiel)?, plafond_sous(None)?);
    let cotisations = match p.bases.get(&BaseAssujettie::BruteDeplafonnee) {
        Some(b) => *b,
        // Un bulletin qui abat pour frais professionnels ne dit pas ici sa base abattue.
        None if p.abattement.is_some() => return Ok(DansLaMasse::Muette),
        None => brut,
    };
    let t1 = match p.bases.get(&BaseAssujettie::BrutePlafonnee) {
        Some(b) => *b,
        None if cotisations <= plafond => cotisations,
        None => return Ok(DansLaMasse::Muette),
    };
    let remunerations = droit::plafond::RemunerationsRegularisees { cotisations, brut };
    Ok(DansLaMasse::Comptee(RepriseComptee { portees, remunerations, t1, plafond, plafond_entier }))
}

/// CE QUI PRECEDE LA PAIE DE `mois` DANS L'ANNEE CIVILE, POUR LA LIMITE D'EXCLUSION DE LA PREVOYANCE (`droit::plafond::
/// CumulDeLaPrevoyance`, CSS D. 242-1 ; BOSS, protection sociale complementaire, § 170 : « Le montant annuel des
/// contributions des employeurs [...] est exclu », `atelier/reference/sources/boss/boss-protection-sociale-complementaire-
/// 20260101.txt` l. 280) : les paies validees du salarie de `v` des mois de la meme annee, strictement avant `mois`, tous
/// contrats confondus, chacune pour ce que son apport porte, ou ce que sa page a ecrit (`annee::ALaLimite`), dont la paie
/// qui calcule compte alors les lignes de ses garanties collectives (`garanties`, `calcul::garanties_collectives`). Une
/// paie qui ne se lit pas refuse, en se nommant : la limite se compte sur toute l'annee, et rien ne se compte zero.
///
/// UNE PAIE REPRISE D'UN ANCIEN LOGICIEL ne dit pas ce qu'il a compte (`importe::PaieVersee`) : la reprise des cumuls de la fiche le dit
/// pour les mois d'avant sa date (`CumulsReprise::prevoyance_patronale`, `prevoyance_de_la_reprise`), sous la limite `limite` et le
/// plafond de l'annee `plafond_annuel` ; vide, ces mois n'y entrent pas.
pub(crate) fn prevoyance_des_mois_anterieurs(
    ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois, garanties: &[droit::forme_bareme::IdDeCotisation],
    limite: &droit::forme_bareme::LimiteDeLaPrevoyance, plafond_annuel: Montant,
) -> R<droit::plafond::CumulDeLaPrevoyance> {
    let textes = droit::avis::textes()?;
    let mut cumul = prevoyance_de_la_reprise(ctx, v, mois, limite, plafond_annuel)?;
    let cle = cle_de_fiche(ctx, v.salarie())?;
    for m in mois.annee().les_mois().into_iter().filter(|m| *m < mois) {
        let refus = |e: &socle::echec::Echec| {
            e.clone().reformuler(|e| format!(
                "Limite de la prévoyance de {} : les paies de {} ne se lisent pas ({}). La limite se compte sur toute l'année.",
                cle, m, e
            ))
            .selon(&textes.limite_de_la_prevoyance)
        };
        for e in v.a_la_limite(m).map_err(|e| refus(&e))? {
            cumul.joindre(&e.map_err(|e| refus(&e))?.dans_le_cumul(garanties));
        }
    }
    Ok(cumul)
}

/// CE QUE LA COMPAGNIE A PAYE DE PREVOYANCE SOUS SON ANCIEN LOGICIEL, dans l'annee de `mois`, tel que la fiche le dit, avec les salaires des
/// memes bulletins, que la limite compte aussi ; rien quand elle ne dit pas les deux (`cumuls_repris_sans_effet` le dit). Ce que
/// l'ancien logiciel a reintegre est ce que la limite lui faisait reintegrer.
fn prevoyance_de_la_reprise(
    ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois, limite: &droit::forme_bareme::LimiteDeLaPrevoyance, plafond_annuel: Montant,
) -> R<droit::plafond::CumulDeLaPrevoyance> {
    use droit::plafond::CumulDeLaPrevoyance;
    if v.refait_une_reprise() {
        return Ok(CumulDeLaPrevoyance::RIEN);
    }
    let dits = CumulsDeLaReprise::du_salarie(ctx, v, mois)?.dates().and_then(|(_, c)| c.prevoyance_patronale.zip(c.remuneration));
    let Some((contributions, remunerations)) = dits else { return Ok(CumulDeLaPrevoyance::RIEN) };
    let reintegree = droit::plafond::prevoyance_a_reintegrer(limite, plafond_annuel, &CumulDeLaPrevoyance::RIEN, contributions, remunerations);
    Ok(CumulDeLaPrevoyance { contributions, remunerations, reintegree })
}

/// CE QUE LA REPRISE DES CUMULS DE LA FICHE DU SALARIE DIT DE L'ANNEE, quand une paie reprise de cette annee l'ouvre, et ce que vaut sa date.
enum CumulsDeLaReprise {
    /// Elle n'en dit rien, ou elle parle d'une autre annee.
    Aucun,
    /// Les cumuls des mois d'avant le mois de sa date.
    Dates(Jour, Box<droit::fiche::CumulsReprise>),
    /// Des cumuls sans date, ou dont la date suit la paie ou une paie validee ici : on ne sait pas de quels mois ils parlent.
    SansDateJuste(Box<droit::fiche::CumulsReprise>),
}

impl CumulsDeLaReprise {
    /// Celle du salarie de `v`, avant `mois`.
    fn du_salarie(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<CumulsDeLaReprise> {
        let mut ouvre = None;
        for m in civils(mois) {
            if let Some(r) = v.reprises(m)?.first() {
                ouvre = Some(r.paie.reprise_des_cumuls());
                break;
            }
        }
        let Some(ouvre) = ouvre else { return Ok(CumulsDeLaReprise::Aucun) };
        let fiche = ctx.fiche_de(v.salarie())?;
        let Some(cumuls) = fiche.reprise.ouvrir(&ouvre).cumuls_reprise.dite().cloned().map(Box::new) else { return Ok(CumulsDeLaReprise::Aucun) };
        let Some(date) = cumuls.date.dite().copied() else { return Ok(CumulsDeLaReprise::SansDateJuste(cumuls)) };
        if date.annee() != mois.annee() {
            return Ok(CumulsDeLaReprise::Aucun);
        }
        let mut suit_une_paie = date.mois_civil() > mois;
        for m in civils(mois).into_iter().filter(|m| *m < date.mois_civil()) {
            suit_une_paie |= v.versees_dans_l_annee(m)?.iter().any(|p| matches!(p, VerseeDansLAnnee::Validee(_)));
        }
        Ok(match suit_une_paie {
            true => CumulsDeLaReprise::SansDateJuste(cumuls),
            false => CumulsDeLaReprise::Dates(date, cumuls),
        })
    }

    /// Ses cumuls, et leur date, quand elle est juste.
    fn dates(self) -> Option<(Jour, Box<droit::fiche::CumulsReprise>)> {
        match self {
            CumulsDeLaReprise::Dates(date, c) => Some((date, c)),
            CumulsDeLaReprise::Aucun | CumulsDeLaReprise::SansDateJuste(_) => None,
        }
    }
}

/// LES CUMULS DE LA REPRISE QUE LA PAIE DE `mois` NE COMPTE PAS, ET CE QUI LEUR MANQUE : la prevoyance deja payee ou les salaires deja soumis a la
/// retraite, sans date juste ; la prevoyance sans les salaires des memes bulletins. La paie se calcule sans eux, et le dit.
pub(crate) fn cumuls_repris_sans_effet(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<Option<Avis>> {
    let textes = droit::avis::textes()?;
    Ok(match CumulsDeLaReprise::du_salarie(ctx, v, mois)? {
        CumulsDeLaReprise::SansDateJuste(c) if c.prevoyance_patronale.is_some() || c.soumis_a_la_retraite.is_some() => Some(
            Avis::avertir(dit!("Les cumuls repris de son ancien logiciel ne sont pas comptés : leur date est à revoir."), &textes.limite_de_la_prevoyance)
                .en_detail(detail!("Sur sa fiche ({}), « Cumuls de l'année à la reprise », dites le premier jour du premier mois payé ici.", droit::page!(Salaries))),
        ),
        CumulsDeLaReprise::Dates(_, c) if c.prevoyance_patronale.is_some() && c.remuneration.is_none() => Some(
            Avis::avertir(dit!("La prévoyance déjà payée cette année n'est pas comptée : il manque les salaires des mêmes bulletins."), &textes.limite_de_la_prevoyance)
                .en_detail(detail!("La limite de l'année dépend aussi des salaires. Sur sa fiche ({}), « Cumuls de l'année à la reprise », dites les salaires soumis depuis le 1er janvier.", droit::page!(Salaries))),
        ),
        CumulsDeLaReprise::Aucun | CumulsDeLaReprise::Dates(..) | CumulsDeLaReprise::SansDateJuste(_) => None,
    })
}

/// CE QUI PRECEDE LA PAIE D'INTERMITTENT DE `mois` DANS L'ANNEE CIVILE, POUR SA RETRAITE COMPLEMENTAIRE (`droit::plafond::
/// tranches_sous_le_plafond_annuel`) : sous le plafond de l'annee `plafond_annuel`, les paies validees d'intermittent du
/// salarie de `v` des mois de la meme annee, strictement avant `mois`, chacune pour ce qu'elle a applique
/// (`calcul::ajouter_a_la_retraite_de_l_annee`). La circulaire Agirc-Arrco 2018-09-DC (annexe A, art. 1) : « les
/// remunerations versees dans l'annee par chaque employeur sont traitees de facon distincte, dans les limites annuelles des
/// assiettes T1 et T2 » : l'annee civile (l'exercice de l'ANI, « entre le 1er janvier et le 31 decembre d'une meme
/// annee »), chez la compagnie seule. Seules se relisent les paies d'intermittent (`VariablesDUnePaie::intermittentes`) :
/// celle d'un CDI du meme salarie a ses tranches du mois et sa propre regularisation (`plafonds_des_mois_anterieurs`) ;
/// les versements de rappels valides de ses contrats d'intermittent finis s'y lisent avec elles.
/// Une paie qui ne se lit pas refuse : les tranches se comptent sur toute l'annee.
///
/// UNE PAIE REPRISE D'UN ANCIEN LOGICIEL ne dit pas ce qu'il a compte (`importe::PaieVersee`) : la reprise des cumuls de la fiche le dit
/// (`CumulsReprise::soumis_a_la_retraite`), dans les tranches `tranches` du meme plafond ; vide, ces mois n'y entrent pas.
pub(crate) fn retraite_des_mois_anterieurs(
    ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois, plafond_annuel: Montant, tranches: &droit::forme_bareme::TranchesDuPlafond,
) -> R<droit::plafond::AnneeAnterieure> {
    use droit::plafond::{PorteesParLaPaie, RemunerationsRegularisees};
    let mut annee = droit::plafond::AnneeAnterieure::sous_le_plafond_annuel(plafond_annuel);
    let soumis = match v.refait_une_reprise() {
        true => None,
        false => CumulsDeLaReprise::du_salarie(ctx, v, mois)?.dates().and_then(|(_, c)| c.soumis_a_la_retraite),
    };
    if let Some(soumis) = soumis {
        let appliquees = droit::plafond::tranches_sous_le_plafond_annuel(soumis, tranches, &annee);
        annee.ajouter(PorteesParLaPaie::Toutes, RemunerationsRegularisees::la_meme(soumis), Montant::ZERO, appliquees);
    }
    let cle = cle_de_fiche(ctx, v.salarie())?;
    for m in mois.annee().les_mois().into_iter().filter(|m| *m < mois) {
        let paies = v.masse_de_la_retraite(m).map_err(|e| {
            e.reformuler(|e| format!(
                "Retraite complémentaire de {} sur l'année : les paies de {} ne se lisent pas ({}). Ses tranches se comptent \
sur les plafonds de l'année (Audiens, Paramètres) : sans ce mois, rien n'est calculé.",
                cle, m, e
            ))
        })?;
        for apport in &paies {
            annee.joindre(apport);
        }
    }
    Ok(annee)
}

/// Les heures supplementaires payees au salarie de `v` dans les mois `avant` de l'annee des heures supplementaires (`variables::mois_de_l_annee_des_heures`), strictement avant `mois` :
/// les paliers annuels d'une convention et son contingent les comptent (`droit::heures_en_plus::supplementaires`). Une
/// paie reprise les dit quand son bulletin a ete lu, que chacune de ses lignes de remuneration est rattachee a sa
/// rubrique (`importe::LigneImprimee`, sa rubrique et son montant) et que celles des heures supplementaires disent leurs
/// heures ; une ligne qu'elle ne rattache pas peut en payer : la reprise des cumuls de la fiche les dit
/// (`CumulsReprise::heures_supplementaires`), sinon le cumul refuse.
pub(crate) fn heures_supplementaires_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, avant: &[Mois], mois: Mois) -> R<HeuresSupplementaires> {
    let regles = ctx.lu.regles()?;
    let de = |p: &VerseeDansLAnnee| -> R<Option<HeuresSupplementaires>> {
        let lignes = match p {
            VerseeDansLAnnee::Validee(a) => return Ok(Some(a.heures_supplementaires)),
            VerseeDansLAnnee::Reprise(r) => &r.paie.lignes,
        };
        let Some(rattachees) = lignes_rattachees(lignes) else { return Ok(None) };
        let mut total = HeuresSupplementaires::ZERO;
        for (rubrique, l) in rattachees {
            if regles.de(rubrique) != crate::heures_en_plus::HEURE_SUPPLEMENTAIRE {
                continue;
            }
            match l.paiement.and_then(crate::ligne::PaiementDeLigne::quantite) {
                Some(crate::ligne::QuantiteDeLigne::Heures(h)) => total += HeuresSupplementaires::d_une_ligne(h, droit::regles::regles()?.ce_que_comptent_les_lignes.heures_supplementaires.compte),
                _ => return Ok(None),
            }
        }
        Ok(Some(total))
    };
    let cumul = Cumul {
        qui: "Heures supplémentaires",
        regle: "Le contingent annuel et ses paliers",
        texte: &droit::avis::textes()?.au_dela_du_contingent,
        manque: "les heures supplémentaires qu'elle a payées",
        case: droit::fiche::CaseCumulsReprise::HeuresSupplementaires,
    };
    cumul_de_l_annee(ctx, mois, avant, v, HeuresSupplementaires::ZERO, de, |r| r.heures_supplementaires, &cumul)
}

/// LES LIGNES DE REMUNERATION D'UNE PAIE REPRISE, CHACUNE SOUS SA RUBRIQUE, quand toutes le sont : une ligne qu'aucune
/// rubrique ne rattache, ou qui ne dit pas son montant (`importe::LigneImprimee::rattachee`), peut payer n'importe quoi,
/// et une paie dont aucun bulletin n'a ete lu (sans ligne) ne dit pas ce qu'elle paie : `None`.
fn lignes_rattachees(lignes: &[crate::importe::LigneImprimee]) -> Option<Vec<(&droit::catalogue::CodeDeRubrique, &crate::importe::LigneImprimee)>> {
    if lignes.is_empty() {
        return None;
    }
    lignes.iter().map(|l| l.montant.and(l.rubrique.as_ref()).map(|r| (r, l))).collect()
}

/// Le montant net des heures en plus deja exonere d'impot pour le salarie de `v` dans l'annee civile, avant `mois` : la
/// limite annuelle de CGI 81 quater le compte (`heures_en_plus`). Une paie validee le porte dans sa base
/// `Assiette::HeuresEnPlusExonere` quand elle paie des heures en plus (sans elle, rien n'est exonere). Ce qu'une paie
/// reprise a exonere, ses pieces ne le gardent pas (`importe::PaieVersee` : ni le bulletin ni la DSN lus n'en gardent
/// rien), et ses lignes ne le disent pas non plus (CGI 81 quater exonere ce que CSS L241-17, I et III, nomme, la
/// majoration d'un forfait en jours comprise, que le catalogue ne range pas a part) : la reprise des cumuls de la fiche
/// le dit (`CumulsReprise::heures_en_plus_exonerees`), sinon le cumul refuse.
pub(crate) fn exonere_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<Montant> {
    let textes = droit::avis::textes()?;
    let de = |p: &VerseeDansLAnnee| -> R<Option<Montant>> {
        Ok(match p {
            VerseeDansLAnnee::Validee(a) => Some(a.heures_en_plus_exonerees),
            VerseeDansLAnnee::Reprise(_) => None,
        })
    };
    let cumul = Cumul {
        qui: "Exonération d'impôt des heures en plus",
        regle: "La limite annuelle",
        texte: &textes.heures_en_plus_sans_impot,
        manque: "le montant net des heures en plus exonéré d'impôt",
        case: droit::fiche::CaseCumulsReprise::HeuresEnPlusExonerees,
    };
    cumul_de_l_annee(ctx, mois, &civils(mois), v, Montant::ZERO, de, |r| r.heures_en_plus_exonerees, &cumul)
}

/// Le salaire d'apprenti, ou la gratification de stage, deja laisse non imposable au salarie de `v` dans l'annee civile, avant `mois` : la limite annuelle
/// de CGI 81 bis le compte (`apprentissage::non_imposable`). Une paie qui ne le porte pas n'est pas celle d'un
/// apprentissage : rien. Une paie reprise ne le dit pas : la reprise des cumuls de la fiche le dit.
pub(crate) fn non_imposable_des_mois_anterieurs(ctx: &Contexte, v: &VariablesDUnePaie, mois: Mois) -> R<Montant> {
    let textes = droit::avis::textes()?;
    let de = |p: &VerseeDansLAnnee| -> R<Option<Montant>> {
        Ok(match p {
            VerseeDansLAnnee::Validee(a) => Some(a.apprenti_non_imposable.into_iter().fold(Montant::ZERO, |x, y| x + y)),
            VerseeDansLAnnee::Reprise(_) => None,
        })
    };
    let cumul = Cumul {
        qui: "Salaire d'apprenti ou gratification de stage non imposable",
        regle: "La limite annuelle d'un SMIC",
        texte: &textes.apprenti_sans_impot,
        manque: "le salaire d'apprenti ou la gratification de stage laissés non imposables",
        case: droit::fiche::CaseCumulsReprise::ApprentiNonImposable,
    };
    cumul_de_l_annee(ctx, mois, &civils(mois), v, Montant::ZERO, de, |r| r.apprenti_non_imposable, &cumul)
}

/// CE QU'UN CUMUL DE L'ANNEE DIT DE LUI DANS SES REFUS : ce qu'il compte (`qui`), sa regle (`regle`) et le texte qui la dit (`texte`), ce qu'une paie
/// reprise ne dit pas de lui (`manque`), et sa case dans la reprise des cumuls de la fiche (`case`).
struct Cumul<'a> {
    qui: &'static str,
    regle: &'static str,
    texte: &'a droit::avis::TexteDAvis,
    manque: &'static str,
    case: droit::fiche::CaseCumulsReprise,
}

/// LE CUMUL DE L'ANNEE, sur les mois `avant`, strictement avant `mois`, de ce que `de` lit de chaque paie versee au salarie de `v`,
/// validee ou reprise d'un ancien logiciel (`VariablesDUnePaie::versees`), depuis `zero`. Le cumul de l'annee ne se devine pas : un
/// mois qui ne se lit pas refuse.
///
/// LA REPRISE DES CUMULS (`droit::fiche::CumulsReprise`, la case `cumuls_reprise` de la fiche, que seule une paie
/// reprise de l'annee ouvre : `annee::VerseeDansLAnnee::reprise_des_cumuls`) : datee de cette annee, elle dit le cumul des mois
/// d'avant le mois de sa date (`de_la_reprise`), et les paies de ces mois-la ne se lisent pas ; les paies de son mois
/// et des suivants s'y ajoutent. Un cumul qu'elle tait se lit sur les pieces, comme sans elle ; une paie validee ici avant sa date,
/// ou une reprise datee apres `mois`, se contredisent, et le refus nomme sa date. Sans reprise de cette annee, une paie
/// reprise qui ne dit pas ce que `de` lit (`None`) refuse en nommant son mois, ce qui lui manque et la case.
///
/// `avant` : les mois qu'il compte, ceux de l'annee civile avant `mois` (`variables::mois_lus`), ou ceux d'une autre annee
/// pour les heures supplementaires (`variables::mois_de_l_annee_des_heures`). La reprise des cumuls dit l'annee civile :
/// sur une autre annee, elle ne dit rien de ce cumul, et chaque paie reprise se lit seule.
fn cumul_de_l_annee<T: Copy + std::ops::Add<Output = T>>(
    ctx: &Contexte,
    mois: Mois,
    avant: &[Mois],
    v: &VariablesDUnePaie,
    zero: T,
    de: impl Fn(&VerseeDansLAnnee) -> R<Option<T>>,
    de_la_reprise: impl Fn(&droit::fiche::CumulsReprise) -> Option<T>,
    cumul: &Cumul,
) -> R<T> {
    let Cumul { qui, regle, texte, manque, case } = cumul;
    let cle = &cle_de_fiche(ctx, v.salarie())?;
    // Une paie d'un mois de l'annee qui ne se lit pas, ou dont ce cumul ne se lit pas : sans ce mois, le cumul ne se
    // connait pas.
    let illisible = |m: Mois, e: socle::echec::Echec| {
        e.reformuler(|e| format!(
            "{} de {} : les paies de {} ne se lisent pas ({}). {} se suit sur toute l'année : sans ce mois, le cumul \
ne se connaît pas.",
            qui, cle, m, e, regle
        ))
        .selon(*texte)
    };
    let mut lues = Vec::new();
    for &m in avant {
        let paies = v.versees_dans_l_annee(m).map_err(|e| illisible(m, e))?;
        lues.push((m, paies));
    }
    // La reprise des cumuls : seule une paie reprise de l'annee l'ouvre ; datee d'une autre annee, elle n'en dit rien.
    let reprise = match lues.iter().flat_map(|(_, paies)| paies).find_map(VerseeDansLAnnee::reprise_des_cumuls) {
        Some(cle_de_la_reprise) => ctx.fiche_de(cle)?.reprise.ouvrir(&cle_de_la_reprise).cumuls_reprise.dite().cloned(),
        None => None,
    };
    // La case que chaque refus de la reprise fait remplir : la reprise des cumuls, sur la fiche du salarie, a la case
    // qui manque quand le refus la connait (sa date, ou ce cumul).
    let reprise_des_cumuls = || droit::fiche::CaseARemplir::du_salarie(cle, &ctx.nomme(cle), droit::fiche::CasePieceSalarie::CumulsReprise);
    let a_reprendre = |dans: Option<droit::fiche::CaseCumulsReprise>, phrase: String| {
        let c = match dans {
            Some(d) => reprise_des_cumuls().a_la_case(d),
            None => reprise_des_cumuls(),
        };
        c.refus(socle::echec::Classe::Refuse, phrase)
    };
    let a_la_date = Some(droit::fiche::CaseCumulsReprise::Date);
    if reprise.as_ref().is_some_and(|r| r.date.is_none()) {
        return Err(a_reprendre(a_la_date, format!(
            "{} de {} : la reprise des cumuls de l'année ne dit pas sa date : le premier jour du premier mois que \
             PuppetPaie paie. Rien n'est calculé.",
            qui, cle
        )));
    }
    // La reprise dit le cumul de l'annee civile : sur une autre annee, elle ne dit rien de ce cumul-ci, et chaque paie
    // reprise se lit seule.
    let civile = avant == civils(mois).as_slice();
    let datee = reprise
        .as_ref()
        .and_then(|r| r.date.dite().copied().map(|d| (d, r)))
        .filter(|(d, _)| civile && d.annee() == mois.annee());
    let (depuis, mut total) = match datee {
        Some((date, r)) => {
            if date.mois_civil() > mois {
                return Err(a_reprendre(a_la_date, format!(
                    "{} de {} : la reprise des cumuls de l'année est datée du {}, après la paie {} ; PuppetPaie paie \
                     à partir de cette date. Corriger sa date. Rien n'est calculé.",
                    qui,
                    cle,
                    date.jj_mm_aaaa(),
                    socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee))
                )));
            }
            // Une case tue laisse lire les pieces, chaque mois a sa place.
            match de_la_reprise(r) {
                Some(avant) => (Some(date), avant),
                None => (None, zero),
            }
        }
        None => (None, zero),
    };
    for (m, paies) in &lues {
        if let Some(date) = depuis.filter(|d| *m < d.mois_civil()) {
            if paies.iter().any(|p| matches!(p, VerseeDansLAnnee::Validee(_))) {
                return Err(a_reprendre(a_la_date, format!(
                    "{} de {} : une paie est validée ici en {}, avant le {} où la reprise des cumuls de l'année dit que \
                     PuppetPaie paie. Corriger la date de la reprise. Rien n'est calculé.",
                    qui,
                    cle,
                    m.libelle(socle::mois::Graphie::Accentuee),
                    date.jj_mm_aaaa()
                )));
            }
            continue;
        }
        for p in paies {
            // Datee sur ou avant le mois d'une paie que l'ancien logiciel a faite, la reprise ne dit pas encore tout ce
            // qu'il a cumule, ou le compterait deux fois : c'est sa date qui est en cause, que la paie reprise dise ou
            // non la grandeur lue.
            let reprise = matches!(p, VerseeDansLAnnee::Reprise(_));
            match (de(p).map_err(|e| illisible(*m, e))?, depuis) {
                (Some(x), None) => total = total + x,
                (Some(x), Some(_)) if !reprise => total = total + x,
                (_, Some(date)) => {
                    return Err(a_reprendre(a_la_date, format!(
                        "{} de {} : la reprise des cumuls de l'année est datée du {}, et l'ancien logiciel a encore payé \
                         {} : sa date est le premier jour du premier mois que PuppetPaie paie, après le dernier que \
                         l'ancien logiciel a payé. Corriger sa date. Rien n'est calculé.",
                        qui,
                        cle,
                        date.jj_mm_aaaa(),
                        m.libelle(socle::mois::Graphie::Accentuee)
                    )));
                }
                (None, None) if !civile => {
                    return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CasePieceEntreprise::DebutAnneeHeuresSupplementaires).refus(
                        socle::echec::Classe::Manque,
                        socle::mots!(
                            "{} de {} : la paie reprise de l'ancien logiciel en {} ne dit pas {}, et l'année des heures \
                             supplémentaires de la compagnie ne commence pas en janvier : ce mois ne se compte pas. \
                             Rien n'est calculé.",
                            qui,
                            cle,
                            m.libelle(socle::mois::Graphie::Accentuee),
                            manque
                        ),
                    ))
                }
                (None, None) => {
                    return Err(a_reprendre(datee.is_some().then_some(*case), format!(
                        "{} de {} : la paie reprise de l'ancien logiciel en {} ne dit pas {}. {} se suit sur toute \
                         l'année : dire dans la reprise des cumuls de l'année ce que l'ancien logiciel avait cumulé à la \
                         date où PuppetPaie a pris la suite. Rien n'est calculé.",
                        qui,
                        cle,
                        m.libelle(socle::mois::Graphie::Accentuee),
                        manque,
                        regle
                    )))
                }
            }
        }
    }
    Ok(total)
}

/// Le compteur tel que le BULLETIN du mois doit le montrer : celui que sa paie trouve (`avant_la_paie`), plus ce que ce
/// mois acquiert et prend. Au bulletin ou le contrat finit, les jours acquis sont ceux que son solde paie (`a_la_fin`).
fn compteur_au_bulletin(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &AuMois, paie: &Paie, carte: &Carte, mois: Mois) -> R<(CompteurConges, Avant)> {
    let eng = &paie.engagement;
    let compte = CompteDuContrat::de(ctx, compagnie, au, carte)?;
    let cle = &compte.cle;
    let fin_du_mois = mois.dernier_jour();
    let (mut cpt, deja, avant) = avant_la_paie(ctx, compagnie, &compte, &fin_du_mois, mois)?;
    let reference = periode_de_reference(&fin_du_mois)?;
    // La presence de CE mois, bornee a la periode de reference.
    if let Some(presence) = eng.periode_payee()?.croise(&reference) {
        cpt.acquis = deja.et(gagnes(&compagnie.imprevus_lus(Ok(cle.clone())), cle, eng.numero.as_ref(), &eng.contrat().debut(), &presence)?).jours()?;
    }
    if let Some(fin) = eng.contrat().fin().filter(|f| f.mois_civil() == mois) {
        cpt.acquis = a_la_fin(compagnie, carte, &fin, cpt.acquis)?;
    }
    cpt.pris += conges_pris_de_la_paie(ctx.lu.catalogues()?, paie)?;
    Ok((cpt, avant))
}

/// LES JOURS `acquis` D'UN CONTRAT QUI FINIT LE `fin` : la duree de son conge, a l'entier superieur (L3141-7), que son
/// indemnite paie (`droit::manieres::CongesALaFin`). Un CDD qu'un CDI
/// poursuit n'en a pas : son compte continue, tel quel (`CompteDuContrat`).
pub(crate) fn a_la_fin(compagnie: &crate::variables::VariablesDeLaCompagnie, carte: &Carte, fin: &Jour, acquis: JoursOuvrables) -> R<JoursOuvrables> {
    match crate::solde::cdi_qui_poursuit(compagnie, carte, fin)? {
        Some(_) => Ok(acquis),
        None => droit::regles::regles()?.manieres.conges_a_la_fin.arrondi.fait(|c| match c {
            droit::manieres::ArrondiDesConges::AChaqueContrat => duree_du_conge(acquis),
        }),
    }
}

/// LE COMPTEUR QUE LA VALIDATION ECRIT dans la paie `p` de `mois` (`etats::CONGES`) : celui que son bulletin montre
/// (`compteur_au_bulletin`), pour un contrat paye au mois dont l'employeur tient les conges, et l'etat avant le mois
/// que le mois suivant reprend (`etats::CONGES_AVANT`) ; `carte` : celle de son engagement. Un contrat declare a la caisse des Conges Spectacles
/// (`calcul::declaree_a_la_caisse_des_conges`, D. 7121-41) n'en a pas : la caisse lui paie ses conges. Un stagiaire non
/// plus : il n'acquiert pas de conges payes (la convention de stage dit ses absences, C. educ. L. 124-13).
pub(crate) fn compteur_ecrit(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, p: &Paie, carte: &Carte, mois: Mois) -> R<Option<(CompteurConges, Avant)>> {
    let Some(au) = l_employeur_tient_les_conges(p)? else { return Ok(None) };
    compteur_au_bulletin(ctx, compagnie, &au, p, carte, mois).map(Some)
}

/// L'employeur tient-il les conges du contrat de la paie `p` : paye au mois, ni stage, ni declare a la caisse des Conges
/// Spectacles (`compteur_ecrit`) ?
fn l_employeur_tient_les_conges(p: &Paie) -> R<Option<AuMois>> {
    let nat = p.engagement.nat()?;
    let Some(au) = nat.au_mois().filter(|_| !nat.stage()) else { return Ok(None) };
    Ok(match crate::calcul::declaree_a_la_caisse_des_conges(p)? {
        true => None,
        false => Some(au),
    })
}

/// Les jours de conges que CETTE paie decompte, lus sur ses lignes : le
/// catalogue marque la rubrique.
pub(crate) fn conges_pris_de_la_paie(catalogues: &droit::catalogue::Catalogues, paie: &Paie) -> R<JoursOuvrables> {
    let jour = &paie.engagement.periode_payee()?.fin();
    let mut total = JoursOuvrables::ZERO;
    for l in &paie.engagement.lignes {
        let r = catalogues.rubrique(l.rubrique(), jour)?;
        if r.conges_pris {
            match l.quantite(r.unite).ok_or_else(|| socle::fichiers::absent("quantite"))? {
                crate::ligne::QuantiteDeLigne::Jours(j) => total += JoursOuvrables::d_une_ligne(j, droit::regles::regles()?.ce_que_comptent_les_lignes.jours_de_conge.compte),
                _ => return Err(socle::refus!(socle::du_logiciel!("La rubrique {} marque des congés pris et ne se compte pas en jours."), r.libelle)),
            }
        }
    }
    Ok(total)
}

// ------------------------------------------------- les lignes d'un mois paye

/// CE QUE LE MOTEUR TIRE DU MOIS D'UN CONTRAT PAYE AU MOIS (`lignes_du_mois`, `stage::lignes_du_mois`) : ses lignes, ce
/// qu'il y a a en dire, ses jours travailles, et ses jours sans remuneration, qui reduisent son plafond.
pub struct LignesDUnMois {
    pub lignes: Vec<LignePaie>,
    /// Les absences, les conges et les heures en plus d'un mois que son contrat coupe, chacun avec sa periode elementaire
    /// (`Engagement::lignes_des_periodes`) ; vide pour un mois d'un seul tenant, dont `lignes` les porte.
    pub des_periodes: Vec<(Periode, LignePaie)>,
    pub avis: Vec<Avis>,
    pub jours_travailles: Jours,
    pub sans_remuneration: droit::plafond::JoursSansRemuneration,
}

impl LignesDUnMois {
    /// Aucune ligne : la saisie se lit sans que le mois se calcule (`refus_de_saisie_incomplete`).
    pub(crate) fn vide() -> LignesDUnMois {
        LignesDUnMois { lignes: Vec::new(), des_periodes: Vec::new(), avis: Vec::new(), jours_travailles: Jours::ZERO, sans_remuneration: droit::plafond::JoursSansRemuneration::aucun() }
    }
}

/// Les jours d'un conge `c` que porte la periode de rang `rang` parmi `bornes` : les siens, la premiere et la derniere
/// periode gardant ceux que le conge a hors du contrat ; toutes ensemble, le conge entier. `None` : aucun.
fn conge_dans_la_periode(c: &CongePris, mois: Mois, bornes: &[Periode], rang: usize) -> R<Option<Periode>> {
    let jours = c.jours(mois)?;
    let Some(p) = bornes.get(rang) else { return Ok(None) };
    let debut = if rang == 0 { jours.debut() } else { jours.debut().max(p.debut()) };
    let fin = if rang + 1 == bornes.len() { jours.fin() } else { jours.fin().min(p.fin()) };
    if debut > fin {
        return Ok(None);
    }
    Periode::du_au(debut, fin).map(Some)
}

/// LE CONTRAT DE LA CARTE BORNE A UN MOIS : son salarie, son premier jour, son salaire et sa duree du travail, ses jours du
/// mois (`presence`), son horaire, la part du mois qu'il paie, l'avenant qui le coupe, et les termes de chacune de ses periodes.
pub(crate) struct MoisAuContrat {
    pub salarie: IdSalarie,
    pub debut_saisi: Jour,
    pub salaire: Par<Montant, NombreDeMois>,
    pub quotite: Par<Heures, NombreDeMois>,
    pub presence: Periode,
    pub horaire: droit::periodes::Horaire,
    pub part: droit::periodes::DecompteDuMois,
    pub avenant: Option<Jour>,
    pub termes: Vec<crate::periodes::TermesDUnePeriode>,
}

/// Le contrat de la carte `e`, de nature `nat`, borne au `mois` (`MoisAuContrat`).
pub(crate) fn mois_au_contrat(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, e: &Carte, nat: &droit::natures::Nature, au: &AuMois, mois: Mois) -> R<MoisAuContrat> {
    let salaire = salaire_mensuel(ctx, e)?;
    let quotite = quotite_du_contrat(ctx, e, nat)?;

    // La date de debut d'un contrat paye au mois : la meme phrase que `engagement::Engagement` (une saisie neuve sans
    // debut ne refuse pas sur « champ 'debut' absent »).
    let Some(contrat) = e.contrat()? else {
        return Err(socle::refus!(
            "{} : saisissez la date de début de son {}, celle du contrat signé, sous « Contrat ».\n\
             Elle identifie le contrat dans la déclaration (S21.G00.40.001) : elle ne se déduit de rien.",
            qui(ctx, e),
            nat.libelle
        ));
    };
    let debut_saisi = contrat.debut();
    // Le contrat borne au mois.
    let presence = crate::contrat_dans_le_mois(&contrat, mois, &qui(ctx, e))?;
    // Le salaire d'un mois incomplet : l'horaire reel du mois, ou la regle de la convention qui en a une
    // (`droit::periodes::part_du_mois`).
    let salarie = salarie_de(e)?.clone();
    let regle = regle_du_mois_incomplet(ctx, &salarie, &presence, mois)?;
    let horaire = horaire_du_mois(ctx, au, &salarie, &debut_saisi, compagnie.premier_engagement(&salarie), mois)?;
    let part = droit::periodes::part_du_mois(&presence, mois, regle, &horaire)?;
    // Les periodes elementaires du mois : une, sauf quand le contrat change en cours de mois.
    let nomme = qui(ctx, e);
    let coupe = crate::periodes::CeQuiCoupe { salarie: &salarie, avant: e.avant.as_ref(), date_modification: e.date_modification, fin_d_apprentissage: e.fin_d_apprentissage, qui: &nomme };
    let bornes = coupe.bornes(ctx, &presence)?;
    let avenant = coupe.avenant(&presence)?;
    let termes = crate::periodes::termes_des_periodes(&bornes, avenant, e.avant.as_ref(), salaire, quotite, mois, regle, &horaire)?;
    Ok(MoisAuContrat { salarie, debut_saisi, salaire, quotite, presence, horaire, part, avenant, termes })
}

/// Les lignes de paie d'un mois de permanent, et ce qu'il y a a en dire.
/// L'ordre des lignes est celui du bulletin : le salaire de base, les
/// absences, les indemnites, les primes ecrites avant, le solde de tout compte, puis les lignes que la carte porte (ses
/// primes, ses repas, ses nuitees),
/// aux limites de tout salarie (`crate::frais_au_dela`). Et les jours travailles du mois.
///
/// UN MOIS QUE LE CONTRAT COUPE (`periodes::CeQuiCoupe`) : une absence, un conge, des heures en plus se comptent dans la
/// periode ou ils tombent, au salaire et a la duree du travail de ces jours-la (`LignesDUnMois::des_periodes`).
pub(crate) fn lignes_du_mois(
    ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, e: &Carte, mois: Mois,
) -> R<LignesDUnMois> {
    let nat = e.nature_lue()?;
    let Some(au) = nat.au_mois() else {
        return Err(socle::refus!("{} n'est pas un contrat payé au mois : ses lignes se saisissent.", nat.libelle));
    };
    let au = &au;
    if nat.stage() {
        return crate::stage::lignes_du_mois(ctx, au, e, mois);
    }
    let MoisAuContrat { salarie, debut_saisi, salaire, quotite, presence, horaire, part, avenant, termes } = mois_au_contrat(ctx, compagnie, e, &nat, au, mois)?;
    let du_mois = Periode::du_mois(mois);
    let fin_mois = du_mois.fin();
    let bornes: Vec<Periode> = termes.iter().map(|t| t.periode).collect();
    let en_periodes = termes.len() > 1;
    let fraction = part.fraction;
    let heures_par_jour = droit::conges::heures_par_jour(quotite, &horaire.jours)?;
    let mut avert = Vec::new();
    if !fraction.est_un_mois() {
        let quoi = if presence != du_mois { "Mois incomplet" } else { "Mois payé en partie" };
        let methode = part.methode(heures_par_jour)?;
        avert.push(Avis::info(dit!("{}, du {} au {} : {}.", quoi, presence.debut().jj_mm_aaaa(), presence.fin().jj_mm_aaaa(), methode.dit()), &methode));
    }

    // La ligne du salaire : la part du mois entier au salaire de la carte ; un mois coupe la refait dans chaque periode
    // (`periodes::engagements_des_periodes`).
    let mois_paye = crate::periodes::TermesDUnePeriode { periode: presence, salaire, quotite, part: part.clone(), heures_par_jour };
    let mut lignes = vec![mois_paye.ligne_du_mois()];
    // Le temps partiel comme la DSN le declare (`Engagement::modalite_temps_travail`) : une duree du contrat inferieure a
    // la plus courte de la duree legale et de la quotite de reference (C. trav. L3123-1).
    let legale = duree_legale(&nat)?;
    let reference = temps_plein(ctx, e, &nat)?;
    // Ce que la carte dit du temps de travail vaut des termes de la saisie ; ceux d'avant un avenant se lisent a leur duree.
    let partiel = |t: &crate::periodes::TermesDUnePeriode| match e.modalite_temps_travail {
        Some(m) if avenant.is_none_or(|a| t.periode.debut() >= a) => m == droit::natures::ModaliteDuTempsDeTravail::TempsPartiel,
        _ => t.quotite < reference,
    };
    // --- la prime d'anciennete de l'annexe I de la 3090, d'un mois entier : l'heure chomee et le mois la lisent
    let mut fiche = crate::fiche_du_salarie(ctx, salarie_de(e)?)?.champs;
    let cle = salarie.clone();
    // Les annees de presence que les suspensions laissent (L1225-54 : `imprevus::anciennete_depuis`).
    let mut sur_l_anciennete = Vec::new();
    // L'anciennete dite, ou l'embauche que ce contrat est (`calcul::DebutDeLAnciennete`) ; ni l'une ni l'autre, la prime
    // qui la lit refuse en nommant la case (`clauses::prime_anciennete`).
    let depuis = match crate::calcul::DebutDeLAnciennete::de(&fiche, debut_saisi, compagnie.premier_engagement(&cle))? {
        crate::calcul::DebutDeLAnciennete::Dite(j) | crate::calcul::DebutDeLAnciennete::Embauche(j) => Some(j),
        crate::calcul::DebutDeLAnciennete::NonDite => None,
    };
    if let Some(depuis) = depuis {
        let (retenu, dit) = crate::imprevus::anciennete_depuis(compagnie, &cle, &depuis, &fin_mois)?;
        fiche.date_anciennete = Some(retenu);
        if retenu != depuis {
            sur_l_anciennete = dit;
        }
    }
    let ent = &ctx.entreprise;
    let jauge = |cle: &droit::minima::ParLaGrille| ent.metier.ouvrir(cle).jauge_annexe_1.dite().copied();
    // L'emploi que l'engagement resout (`emploi_de_la_carte`), une fois : la prime et le solde de tout compte le lisent.
    let emploi = crate::emploi_de_la_carte(ctx, e, &crate::salarie_nomme(ctx, e.salarie.as_ref()))?;
    // Le salaire conventionnel de la prime : celui de la grille des minima qui lie la compagnie ce mois-la.
    let minima = droit::minima::table()?;
    let grille = || match ent.idcc.dite() {
        Some(idcc) => Ok(crate::minima::grille_du_mois(ctx, &minima, idcc, ent.organisation_patronale.dite(), mois)?.map(|(grille, _, _, _)| grille)),
        None => Ok(None),
    };
    let pa = clauses::prime_anciennete(ent.idcc.dite(), ent.annexe_convention.dite().copied(), &fiche, &crate::solde::dit_par(&ctx.lu, e, &emploi)?, &fin_mois, jauge, grille)?;
    // Le salaire conventionnel est celui d'un temps plein : L3123-5, la remuneration d'un temps partiel « est
    // proportionnelle a celle du salarie qui [...] occupe a temps complet un emploi equivalent »
    // (`atelier/reference/sources/code-du-travail/xml/L3123-5.xml`).
    let compte = droit::regles::regles()?.salaire_d_un_temps_partiel.compte;
    let d_un_temps_complet = NonNul::de(legale * NombreDeMois::UN).ok_or_else(|| socle::echec::livree(&droit::natures::BASE, "quotite_reference_defaut"))?;
    let prime_du_mois = |t: &crate::periodes::TermesDUnePeriode| match &pa {
        Some(clauses::Prime { base: Some(base), pourcentage, .. }) => compte.de(*base, t.quotite * NombreDeMois::UN, d_un_temps_complet).au_centime().fois_taux(*pourcentage).au_centime(),
        _ => Montant::ZERO,
    };
    // Chaque periode, telle que ses absences se mesurent.
    let mois_des_periodes: Vec<crate::imprevus::MoisDuContrat> = termes
        .iter()
        .map(|t| crate::imprevus::MoisDuContrat {
            presence: t.periode,
            mois,
            salaire_du_mois: t.salaire_paye(),
            heures_par_jour: t.heures_par_jour,
            jours_payes: t.part.jours,
            horaire: &horaire,
            heure: crate::activite_partielle::TermesDeLHeure {
                salaire: t.salaire + prime_du_mois(t).par(NonNul::une()),
                quotite: t.quotite,
                partiel: partiel(t),
                alternance: e.en_alternance_le(&nat, &t.periode.debut()),
            },
            une_periode: en_periodes,
        })
        .collect();
    // Ce qui a sa periode, dans l'ordre des periodes.
    let mut datees: Vec<(Periode, LignePaie)> = Vec::new();
    // L'entreprise dit quels jours feries elle chome.
    let chomes = ctx.entreprise.feries_chomes();

    // --- les conges pris : une retenue, et une indemnite qui la couvre
    let mut pris = JoursOuvrables::ZERO;
    for c in e.conges_pris.iter().flatten() {
        pris += jours_ouvrables_de(c, mois, chomes)?;
    }
    if !pris.est_nul() {
        // Ce que chaque periode en retire : ses jours, le salaire d'un jour ouvrable a ses termes, et leur produit.
        let mut retires: Vec<(Periode, JoursOuvrables, Par<Montant, JoursOuvrables>, Montant)> = Vec::new();
        for (rang, t) in termes.iter().enumerate() {
            let mut siens = JoursOuvrables::ZERO;
            for c in e.conges_pris.iter().flatten() {
                if let Some(p) = conge_dans_la_periode(c, mois, &bornes, rang)? {
                    siens += jours_ouvrables(&p, chomes)?;
                }
            }
            if siens.est_nul() {
                continue;
            }
            // Le salaire d'un jour ouvrable de la periode : une periode sans jour ouvrable n'a pas de conge a retenir.
            let Some(jours) = NonNul::de(jours_ouvrables(&t.periode, chomes)?) else {
                return Err(socle::refus!(
                    "{} : {} de congés pris (en jours ouvrables), et sa période du {} au {} n'a aucun jour ouvrable : un congé pris se date dans la période du contrat.",
                    qui(ctx, e),
                    en_jours(siens),
                    t.periode.debut().jj_mm_aaaa(),
                    t.periode.fin().jj_mm_aaaa()
                ));
            };
            let taux = (t.part.fraction * t.salaire).par(jours).au_centime();
            retires.push((t.periode, siens, taux, (taux * siens).au_centime()));
        }
        let (cpt, _, _) = avant_la_paie(ctx, compagnie, &CompteDuContrat::de(ctx, compagnie, au, e)?, &presence.fin(), mois)?;
        let maintien: Montant = retires.iter().map(|r| r.3).sum();
        let ind = cpt.indemnite_des_jours(pris, maintien)?;
        // L'indemnite du conge entier, repartie entre les periodes comme ce qu'elles en retirent : la derniere a le reste.
        let mut reste = ind.retenu;
        let (partage, en_tout) = (droit::regles::regles()?.manieres.conge_d_un_mois_coupe.part, NonNul::de(maintien));
        for (rang, (p, siens, taux, retire)) in retires.iter().enumerate() {
            let sienne = match en_tout.filter(|_| rang + 1 < retires.len()) {
                Some(en_tout) => partage.fait(|c| match c {
                    droit::manieres::PartDuConge::CelleDeSonSalaire => ind.retenu.par(en_tout) * *retire,
                }).au_centime(),
                None => reste,
            };
            reste -= sienne;
            datees.push((*p, LignePaie::composee(ABSENCE_CONGES_PAYES, en_jours_de_ligne(*siens, *taux)?)));
            datees.push((*p, LignePaie::du_mois(au, droit::catalogue::RubriqueDuMois::IndemniteCongesPayes, des_jours(sienne, *siens)?)));
        }
        let regles = droit::permanents::regles()?;
        let indemnisation = &regles.conges_payes.indemnisation.source;
        avert.push(
            Avis::info(dit!("{} de congés pris, payés {}. Il lui reste {}.", en_jours(pris), euros(ind.retenu), en_jours(cpt.solde() - pris)), indemnisation)
                .en_detail(detail!("En jours ouvrables. Le dixième de sa rémunération donne {}, le maintien de son salaire {} : le plus haut se paie.", euros(ind.dixieme), euros(ind.maintien))),
        );
        if cpt.solde() < pris {
            avert.push(Avis::avertir(
                dit!("{} de congés pris pour {} acquis : c'est une avance, son compteur passe en négatif.", en_jours(pris), jours_dits(cpt.solde())),
                &textes()?.conges_par_anticipation,
            ));
        }
        avert.extend(cpt.avertissements.iter().cloned());
        avert.extend(avertir_feries(ctx, &presence)?);
    }

    // --- les imprevus : un arret de travail, une suspension, saisis une fois sur le salarie (`imprevus`)
    let mut absents = Jours::ZERO;
    let mut sans_remuneration = std::collections::BTreeSet::new();
    let mut reduits = std::collections::BTreeMap::new();
    for m in &mois_des_periodes {
        let x = crate::imprevus::lignes_du_mois(ctx, compagnie, e, mois, m, &mois_des_periodes, au)?;
        datees.extend(x.lignes.into_iter().map(|l| (m.presence, l)));
        // Un avis de l'arret entier se dit une fois, meme quand l'arret traverse deux periodes.
        for a in x.avis {
            if !en_periodes || !avert.contains(&a) {
                avert.push(a);
            }
        }
        absents += x.absents;
        sans_remuneration.extend(x.sans_remuneration);
        reduits.extend(x.reduits);
    }
    let mut des_periodes: Vec<(Periode, LignePaie)> = Vec::new();
    let mut ranger = |datees: Vec<(Periode, LignePaie)>, lignes: &mut Vec<LignePaie>| match en_periodes {
        true => des_periodes.extend(datees),
        false => lignes.extend(datees.into_iter().map(|(_, l)| l)),
    };
    ranger(datees, &mut lignes);
    // LES JOURS TRAVAILLES DU MOIS (S21.G00.53, unite 12 ; le certificat d'emploi Conges Spectacles) : ceux que l'horaire
    // du salarie programme dans le contrat (`droit::conges::JoursTravailles`, l'horaire reel de `part_du_mois`, les feries
    // qu'il ne voit pas payes hors), moins ceux qu'un arret ou une suspension non remuneree retire. La caisse les demande
    // pour « les autres emplois » que l'artiste : « renseigner l'unite de mesure en jours (code 12) » (Audiens, fiche de
    // specificites, `atelier/reference/sources/audiens-dsn/audiens-fiche-specificites-conges-spectacles-20261023.txt`,
    // l. 96-102). Les jours d'un contrat paye au mois sont ceux que son horaire
    // programme (fiche DSN 2640, `droit::conges::JoursTravailles`).
    let reel = droit::periodes::part_du_mois(&presence, mois, droit::periodes::RegleDuMoisIncomplet::HoraireReel, &horaire)?;
    let jours_travailles = (reel.jours - absents).max(socle::grandeurs::Jours::ZERO);

    // --- les primes ecrites avant que les primes soient des lignes (`carte::FaitQuiOuvre::PrimesEcrites`)
    // Une prime de la carte versee ce mois (`plafond_du_mois` : BOSS, assiette generale, § 860 et 920).
    let mut prime_versee = false;
    // Sa rubrique, seule la compagnie la dit : une prime qui ne la dit pas est une saisie a finir, qui nomme la case.
    for pr in e.primes.iter().flatten() {
        let montant = courte(pr.montant);
        prime_versee |= montant > Montant::ZERO;
        let Some(rubrique) = pr.rubrique.clone() else {
            return Err(crate::a_finir(format!(
                "{}{}« Rubrique » de la prime de {}. Donnez-lui sa rubrique dans la case « Primes », ou retirez-la et ajoutez une ligne de sa rubrique.",
                qui(ctx, e),
                crate::carte::A_REMPLIR,
                euros(montant)
            )));
        };
        // Une prime se paie en une fois, dans l'unite de la rubrique que la compagnie dit ; le libelle qu'elle a saisi la
        // nomme (deux primes d'une meme rubrique, deux lignes qu'on distingue au bulletin), vide celui de sa rubrique.
        let unite = ctx.lu.catalogues()?.rubrique(&rubrique, &fin_mois)?.unite;
        let libelle = pr.libelle.as_ref().map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
        lignes.push(LignePaie::composee_nommee(rubrique, PaiementDeLigne::une_fois(unite, montant), libelle));
    }

    // --- les heures supplementaires d'un temps plein, complementaires d'un temps partiel
    let (l, a) = crate::heures_en_plus::lignes(ctx, compagnie, au, e, mois, &termes, &partiel)?;
    ranger(l, &mut lignes);
    avert.extend(a);

    // --- ce que le mois verse de la prime d'anciennete
    if let Some(pa) = &pa {
        let Some(base_conv) = pa.base else {
            return Err(socle::refus!("{} : prime d'ancienneté ({}) — {}.", qui(ctx, e), clauses::nom(ent.idcc.dite()), pa.pourquoi.iter().map(ToString::to_string).collect::<String>()));
        };
        let pourcentage = pa.pourcentage;
        let reference = legale;
        // Un mois que le contrat coupe la paie a la duree du travail de chaque periode (`prime_du_mois`, L3123-5), pour les
        // jours travailles ou elle vaut.
        let jours_du_contrat: Jours = termes.iter().map(|t| t.part.jours).sum();
        // Le cumul s'arrondit, pas chaque part : le mois entier se retrouve au centime.
        let en_tout = NonNul::de(jours_du_contrat).filter(|_| en_periodes);
        let (mut exacte, mut entiere, mut montant) = (Montant::ZERO, Montant::ZERO, Montant::ZERO);
        for (t, m) in termes.iter().zip(&mois_des_periodes) {
            let au_mois = prime_du_mois(t);
            exacte += match en_tout {
                Some(en_tout) => au_mois.par(en_tout) * t.part.jours,
                None => au_mois,
            };
            let sienne = exacte.au_centime() - entiere;
            entiere += sienne;
            montant += m.part_remuneree(sienne, &sans_remuneration)?;
        }
        // LE MOIS SANS SALAIRE NE LA VERSE PAS. L'art. 3.11 (3090, annexe I) la calcule « de 1 % du salaire
        // conventionnel, versée mensuellement », et ne dit rien de l'absence. Une telle clause « concerne uniquement le
        // mode de calcul de la prime, indépendant du salaire réel, sans pour autant reconnaître au salarié le droit de la
        // percevoir même en cas de suspension de son contrat de son chef », et la reduire en proportion de l'absence est
        // legitime (Cass. soc. 12/05/1980, n° 79-40.306, `atelier/reference/sources/prime-anciennete-absence/
        // cass-soc-19800512-79-40306-transcription.txt`) ; le salarie « ne peut toutefois pas prétendre au versement de
        // cette prime pendant son absence pour maladie non rémunérée » (Cass. soc. 02/04/2025, n° 23-22.190,
        // `cass-soc-20250402-23-22190-JURITEXT000051464760.xml`, point 7) ; et toutes les absences, « hormis celles qui
        // sont légalement assimilées à un temps de travail effectif », la reduisent de la meme facon (Cass. soc.
        // 23/06/2009, n° 07-42.677, `cass-soc-20090623-07-42677-JURITEXT000020801203.xml`). L'art. 3.11 n'a pas
        // d'alinea propre et se lit comme les clauses que ces arrets jugent. Elle perd donc ce que le salaire perd
        // pour les jours sans remuneration du mois (une suspension non remuneree, un arret non maintenu :
        // `imprevus::lignes_du_mois`), par le meme calcul, au meme taux de l'heure (`MoisDuContrat::part_remuneree`, dans chaque periode) :
        // rien un mois entier sans salaire, la meme part un mois en partie suspendu, entiere quand l'absence est payee
        // (une suspension remuneree, un arret maintenu). Ce qu'elle verse reste un element du travail du mois : il ne
        // rend pas son plafond au mois (`plafond_du_mois`).
        // Une prime se paie en une fois, dans l'unite de sa rubrique ; un mois sans aucun jour remunere n'en a pas.
        let unite = ctx.lu.catalogues()?.rubrique(clauses::RUBRIQUE_PRIME_ANCIENNETE.code(), &fin_mois)?.unite;
        if montant > Montant::ZERO {
            lignes.push(LignePaie::composee(clauses::RUBRIQUE_PRIME_ANCIENNETE.code().clone(), PaiementDeLigne::une_fois(unite, socle::grandeurs::courte(montant))));
        }
        let durees = termes.iter().map(|t| format!("{} h", virgule(t.quotite))).collect::<Vec<_>>();
        let proratise = if termes.iter().any(|t| t.quotite != reference) { format!(" proratisé à {}", durees.join(" puis ")) } else { String::new() };
        let versee = if montant == entiere { detail!("") } else { detail!(", {} pour les jours rémunérés du mois", euros(montant)) };
        avert.push(Avis::info(dit!("Prime d'ancienneté : {}, {} % de son salaire conventionnel.", euros(montant), virgule(pourcentage)), &pa.selon).en_detail(detail!(
            "{} de présence. {} % de {}{} : {}{}.",
            pa.annees.ans_revolus_dits(),
            virgule(pourcentage),
            euros(base_conv),
            proratise,
            euros(entiere),
            versee
        )));
        // Ce que les suspensions ont retire des annees de presence se dit avec la prime.
        avert.extend(sur_l_anciennete);
    }

    // --- les lignes de la carte : ses primes, ses frais et ses avantages en nature
    let de_la_carte = match &e.lignes {
        Some(l) => crate::frais_au_dela(crate::entrees_des_frais(ctx, e, l.clone(), mois, &qui(ctx, e))?)?,
        None => Vec::new(),
    };

    // --- le solde de tout compte, le mois ou le contrat se termine
    if let Some(f) = e.fin {
        if du_mois.contient(&f) {
            // Un mois coupe a ses lignes par periode : son salaire a chaque terme, et ce qui y tombe (`des_periodes`). Le solde
            // compte la remuneration de tout le mois, lignes de la carte comprises.
            let mut deja: Vec<LignePaie> = match en_periodes {
                true => termes.iter().map(|t| t.ligne_du_mois()).chain(des_periodes.iter().map(|(_, l)| l.clone())).chain(lignes.iter().skip(1).cloned()).collect(),
                false => lignes.clone(),
            };
            deja.extend(de_la_carte.iter().cloned());
            let (l, a) = crate::solde::solde_de_tout_compte(ctx, compagnie, au, e, &emploi, mois, &deja)?;
            lignes.extend(l);
            avert.extend(a);
        }
    }

    // --- ce que la carte verse, dans le plafond du mois
    // Un avantage en nature qui vaut pour le mois, que la carte verse ce mois (`plafond_du_mois` : BOSS, assiette generale,
    // § 830). Son montant est ce que la ligne dit qu'elle paie (`LignePaie::montant_dit`) ; une ligne qui ne le dit pas
    // encore ne maintient rien. Une prime versee ce mois (`plafond_du_mois` : BOSS, assiette generale, § 860 et 920) : une
    // prime ecrite avant (ci-dessus), ou une ligne d'une rubrique de nature prime qui paie un montant ; un rappel de
    // salaire n'en est pas (`ligne::RappelDeSalaire`).
    let mut avantage_maintenu = false;
    for l in e.lignes() {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &fin_mois)?;
        let paye = l.montant_dit().is_some_and(|m| m > Montant::ZERO);
        avantage_maintenu |= crate::avantage_du_mois(&r, l) && paye;
        prime_versee |= r.nature == droit::catalogue::NatureDeRubrique::Prime && !matches!(l, LignePaie::Rappel(_)) && paye;
    }
    lignes.extend(de_la_carte);
    let sans_remuneration = plafond_du_mois(sans_remuneration, &presence, prime_versee, avantage_maintenu).avec_les_reduits(reduits);
    Ok(LignesDUnMois { lignes, des_periodes, avis: avert, jours_travailles, sans_remuneration })
}

/// LES JOURS DU MOIS QUI REDUISENT LE PLAFOND DE LA PAIE (`droit::plafond::JoursSansRemuneration`) : les jours d'absence
/// sans remuneration que les imprevus disent (`imprevus::lignes_du_mois` : CSS R. 242-2, I, al. 4, dernier tiret ; BOSS,
/// assiette generale, § 820-850), sauf ce que la paie du mois verse d'autre pendant eux (`boss/boss-assiette-generale-
/// 20260801.txt`) : une prime, dans un mois sans aucun jour travaille ni remunere. § 860 (l. 1171-1176), « En cas
/// d'absence de maintien de salaire mais de versement, durant un mois ne comportant aucune periode travaillee, d'autres
/// elements de remuneration, notamment des primes, [...] si les conditions de ce versement sont prevues par la
/// reglementation, un accord collectif ou le contrat de travail, le plafond du mois lors duquel le versement est prevu ne
/// peut etre reduit » ; § 920, 1er alinea (l. 1208-1210), quand des elements « ne visant pas directement au maintien de
/// salaire sont verses sans etre rattaches a une periode d'emploi anterieure, un plafond mensuel entier s'applique,
/// eventuellement proratise si le salarie est habituellement a temps partiel », et son exemple (l. 1224-1228) : la prime
/// « versee en application d'une convention ou d'un accord collectif ou encore du contrat de travail » se rattache a la
/// periode de versement.
/// Une prime de la carte de montant positif (`saisie::Prime`) est un tel element : le rappel de salaire, que le § 920
/// rattache a la periode qu'il corrige (l. 1229-1231, « aucun plafond n'est applicable »), se saisit sur sa propre
/// rubrique, en ligne de la carte (`ligne::RappelDeSalaire`), et se cotise au contexte du mois qu'il corrige, sous le
/// plafond de ce mois (`rappel::RappelCotise`) : il n'ouvre rien dans le mois ou il est verse. La prime d'anciennete de la
/// convention n'en est pas (`lignes_du_mois`).
///
/// L'AVANTAGE EN NATURE MAINTENU (`avantage_maintenu` : une ligne de la carte du mois d'un avantage qui vaut pour le mois,
/// `crate::avantage_du_mois`, de montant positif). Le texte, § 830 (l. 1146-1157) : « Sont assimilées à une absence
/// rémunérée par l'employeur : [...] le maintien d'un avantage en nature par l'employeur », et « L'absence avec maintien
/// d'un avantage en nature par l'employeur est assimilée à une absence rémunérée par l'employeur. Le plafond ne peut donc
/// pas être réduit. » La ligne d'un logement, d'un vehicule, d'outils NTIC ou d'un autre
/// avantage sur la carte du mois dit que la compagnie le maintient ce mois-la (le bulletin le porte et le cotise) ; elle
/// n'a pas de jour, et vaut donc pendant chacune des absences du mois, dont aucun jour ne reduit le plafond. Un avantage
/// retire en cours de mois, avant une absence, ne se distingue pas sur la carte. Un repas fourni est un fait du jour
/// (`crate::avantage_du_mois`) : il ne dit rien d'une absence.
///
/// Le prorata du contrat (R. 242-2, I, al. 3) et la correction du temps partiel (§ 910) s'appliquent ensuite
/// (`droit::plafond::plafond_de_la_periode`).
fn plafond_du_mois(
    sans_remuneration: std::collections::BTreeSet<socle::date::Jour>, presence: &Periode, prime_versee: bool, avantage_maintenu: bool,
) -> droit::plafond::JoursSansRemuneration {
    if avantage_maintenu {
        return droit::plafond::JoursSansRemuneration::aucun();
    }
    let aucun_jour_remunere = presence.jours().all(|j| sans_remuneration.contains(&j));
    if prime_versee && aucun_jour_remunere {
        return droit::plafond::JoursSansRemuneration::aucun();
    }
    droit::plafond::JoursSansRemuneration::de(sans_remuneration)
}

/// Ce que le moteur a retire du decompte des jours ouvrables, et ce qu'il n'a
/// pas pu retirer : a chaque mois qui porte un ferie.
fn avertir_feries(ctx: &Contexte, presence: &Periode) -> R<Vec<Avis>> {
    let dits = ctx.entreprise.feries_chomes();
    let tous = feries::chomes_entre(presence, Some(droit::fiche::JoursFeriesChomes::Tous))?;
    if tous.is_empty() {
        return Ok(vec![]);
    }
    let chomes = feries::chomes_entre(presence, dits)?;
    let liste = |l: &socle::feries::Jours| {
        let mut l = l.clone();
        l.sort();
        l.iter().map(|(j, nom)| (j.jj_mm_aaaa(), nom.clone())).collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    if !chomes.is_empty() {
        out.push(
            Avis::info(dit!("{} : pas de congé décompté ce jour-là.", socle::ecran::compte(chomes.len(), "jour férié chômé", "jours fériés chômés")), &textes()?.jours_feries)
                .en_detail(detail!("{}.", liste(&chomes).iter().map(|(j, n)| format!("{} le {}", n, j)).collect::<Vec<_>>().join(", "))),
        );
    }
    let restants: socle::feries::Jours = tous.iter().filter(|(j, _)| !chomes.iter().any(|(c, _)| c == j)).cloned().collect();
    if !restants.is_empty() && dits.is_none() {
        out.push(
            Avis::avertir(dit!("Un jour férié est compté comme travaillé : dites lesquels la compagnie chôme, dans {}.", droit::page!(Employeur)), &textes()?.jours_feries)
                .en_detail(detail!("{}. La case est « Jours fériés chômés », une fois pour toutes.", liste(&restants).iter().map(|(j, n)| format!("{} ({})", n, j)).collect::<Vec<_>>().join(", "))),
        );
    }
    Ok(out)
}

/// Le compteur d'un permanent a la fin du mois et l'indemnite de son solde.
pub struct Provision {
    pub report_restant: JoursOuvrables,
    pub acquis: JoursOuvrables,
    pub pris: JoursOuvrables,
    pub solde: JoursOuvrables,
    pub avertissements: Vec<crate::Avis>,
    pub indemnite: Option<droit::conges::IndemniteDesJours>,
}

/// La provision de conges d'un permanent a la fin de `mois`, lue dans la paie ecrite `paie` de ce mois : le compteur
/// que son bulletin montre (`Paie::conges`, ecrit a la validation), dont l'assiette du dixieme compte aussi le brut du
/// mois (`brut_du_mois`, celui de sa paie ecrite), et l'indemnite de son solde (`provision_du_compteur`).
/// `salaire_mensuel` : la valeur de l'engagement ; absente, elle se refuse. `None` : un contrat sans compteur de
/// l'employeur (declare a la caisse des Conges Spectacles, ou un stage). Refus : une paie validee qui ne porte pas le compteur
/// qu'elle devrait.
pub fn provision_conges_de(paie: &Paie, mois: Mois, brut_du_mois: Montant, salaire_mensuel: Option<&Par<Montant, NombreDeMois>>) -> R<Option<Provision>> {
    let Some(ecrit) = paie.conges.as_ref() else {
        if paie.engagement.nat()?.stage() || paie.declaree_a_la_caisse_des_conges()? {
            return Ok(None);
        }
        return Err(socle::refus!(
            "{} : la paie validée de {} ne porte pas le compteur de congés que son bulletin montre. Revalider l'engagement.",
            paie.engagement.salarie, mois
        ));
    };
    let mut cpt = ecrit.clone();
    cpt.remuneration_periode += brut_du_mois;
    let Some(salaire) = salaire_mensuel else {
        return Err(socle::refus!(
            "{} : son engagement payé au mois ne dit pas son salaire mensuel brut : l'indemnité de ses congés au maintien ne se calcule pas. Le saisir dans la case « Salaire mensuel brut ».",
            paie.engagement.salarie
        ));
    };
    provision_du_compteur(cpt, mois, *salaire).map(Some)
}

/// UN CONTRAT FINI LE `fin` DOIT-IL ENCORE SES CONGES A LA FIN DE `mois` ? Son solde les a payes, sauf le CDD (la carte `e`)
/// qu'un CDI poursuit apres le mois ; commence ce mois-ci, ce CDI porte deja ses jours (`avant_la_paie`).
pub fn conges_encore_dus(compagnie: &crate::variables::VariablesDeLaCompagnie, e: &Carte, fin: &Jour, mois: Mois) -> R<bool> {
    Ok(crate::solde::cdi_qui_poursuit(compagnie, e, fin)?.is_some_and(|cdi| cdi.mois_civil() > mois))
}

/// LA PROVISION D'UN COMPTEUR a la fin de `mois` : son solde, et l'indemnite de ce solde quand il est positif, le
/// dixieme ou le maintien (C. trav. L3141-24, `droit::permanents::indemnite_des_jours`), le maintien au salaire
/// mensuel `salaire` reparti sur les jours ouvrables du mois.
pub fn provision_du_compteur(cpt: CompteurConges, mois: Mois, salaire: Par<Montant, NombreDeMois>) -> R<Provision> {
    let solde = cpt.solde();
    let indemnite = if solde > JoursOuvrables::ZERO {
        Some(cpt.indemnite_des_jours(solde, (crate::solde::salaire_d_un_jour_ouvrable(salaire, mois, None)? * solde).au_centime())?)
    } else {
        None
    };
    Ok(Provision { report_restant: cpt.report_restant(), acquis: cpt.acquis, pris: cpt.pris, solde, avertissements: cpt.avertissements.clone(), indemnite })
}

/// LE COMPTEUR DE CONGES QUE LA FICHE DU SALARIE REPREND d'un ancien logiciel (`conges_reprise`), a sa date : celui du
/// premier jour paye ici, donc du dernier jour que l'ancien logiciel a paye. `None` : la fiche ne dit pas de reprise.
pub fn compteur_a_la_reprise(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &AuMois, cle_salarie: &IdSalarie) -> R<Option<CompteurConges>> {
    let Some(compte) = CompteDuContrat::a_la_reprise(ctx, au, cle_salarie)? else { return Ok(None) };
    let date = compte.debut;
    Ok(Some(avant_le_mois(ctx, compagnie, &compte, &date, date.mois_civil())?.compteur))
}

/// CE QUE LE SALARIE GAGNE PAR MOIS A LA REPRISE, au jour `date` (le premier paye ici) : le brut de ses paies du dernier mois
/// repris avant lui. Vide : aucun mois n'est repris, ou une de ses paies ne dit pas son brut. La case « Salaire du mois » de
/// sa fiche le montre, et ce qu'elle dit passe devant (`droit::fiche::CongesReprise::salaire_du_mois`).
pub fn salaire_a_la_reprise(ctx: &Contexte, salarie: &IdSalarie, date: &Jour) -> R<Option<Montant>> {
    let importes = crate::importe::tous(&ctx.lu)?;
    let siennes = || importes.iter().filter(|i| i.objet().carte().salarie.as_ref() == Some(salarie)).flat_map(|i| i.paies()).filter(|(m, _)| **m < date.mois_civil());
    let Some(dernier) = siennes().map(|(m, _)| *m).max() else { return Ok(None) };
    Ok(siennes().filter(|(m, _)| **m == dernier).map(|(_, p)| p.brut_lu()).sum())
}

/// Les mois de l'annee civile avant `mois`, que comptent les cumuls de l'annee civile (`cumul_de_l_annee`).
fn civils(mois: Mois) -> Vec<Mois> {
    crate::variables::mois_lus(mois).into_iter().collect()
}
