//! LES TROIS ETATS D'UN ENGAGEMENT, pour un mois :
//!
//! - EN SAISIE (`EnSaisie`) : il se calcule a mesure pour l'ecran ; rien ne peut partir de lui ;
//! - VALIDE (`Valide`) : « Valider l'engagement » a ecrit, dans l'engagement, `valide` : la date, le numero de sa
//!   version et sa saisie telle qu'elle etait ; et, dans le fichier de chaque mois qui est son chapitre (`paies`), sa
//!   paie calculee, avec les fiches que son calcul a lues. Tout ce qui part part d'elles (`validees_du_mois`,
//!   `Valide::paie`) ;
//! - DOCUMENTS PARTIS (`Partis`) : un fait du journal, pas un etat de la paie : les documents du mois (bulletin,
//!   certificat Conges Spectacles, AER) sont partis au salarie. La couche des envois le dit (`departs`) ; les versions
//!   et les rectificatifs s'en tirent.
//!
//! Trois types, et seul un engagement valide (ou parti, qui l'est) donne une paie a qui fabrique un document : un
//! engagement en saisie n'a pas de `paie`.
//!
//! LES VERSIONS DATEES. Tant que rien n'est parti d'un engagement, il se modifie librement, sans historique. Des qu'un
//! envoi est parti sur sa version (`departs`), une revalidation qui le change garde dans l'engagement la version d'avant
//! (`versions` : sa saisie telle qu'elle etait, la date de sa validation et celle ou elle a ete remplacee ; ses paies des mois
//! que la revalidation change se gardent sous son numero dans le fichier de leur mois, `paies::de_la_version`), et le present prend le numero suivant. Une
//! revalidation qui ne change rien ne fait pas de version. Une
//! version passee ne se reecrit jamais. Ce qui est a refaire (`a_refaire`) se tire de la comparaison entre le present et
//! la version sur laquelle chaque envoi est parti.
//!
//! UNE PAIE VALIDEE EST ECRITE, ET SE LIT TELLE QU'ELLE EST ECRITE (`tels_qu_ecrits`, par ou passe tout ce qui lit une
//! paie validee : l'ecran, les exports, les declarations, les documents, les envois) : sa lecture ne la recalcule jamais
//! (Leandre, 08/12/2026 : « Validé elle rentre dans le mois », « Pour écrire dans un livre on l'ouvre »). Rien de ce qui
//! change apres sa validation (une fiche, la saisie du mois, un autre engagement du salarie, une regle datee, le code qui
//! calcule) ne la refait d'elle-meme : pour la changer, on rouvre l'engagement (`modifier`) et on le revalide. Un
//! engagement en saisie n'entre nulle part (« En brouillon elle rentre nulle part »).
//!
//! VALIDER, C'EST VALIDER L'ENGAGEMENT ET SES MOIS (SES CHAPITRES), une fois (Leandre, 08/12/2026 : « le livre c'est
//! l'engagement […] il a des chapitres mois par mois »). Ses chapitres vont jusqu'a sa fin, sans depasser douze mois
//! devant le geste qui les donne (`stock::Validation::chapitres_jusqu_a`) : la validation, douze mois apres le mois
//! valide ; la fabrication des bulletins d'un mois, douze mois apres lui, pour chaque engagement en cours
//! (`prolonger_les_chapitres`). Au-dela, l'engagement ne touche aucun mois (`stock::Objet::couvre`).
//! La validation calcule et ecrit la page de chacun de ses chapitres, une fois (`paies_a_valider`) ; la prolongation
//! ecrit celles des chapitres qu'elle ajoute, sous la validation de l'engagement (`EnValidation`). Une page se lit
//! telle qu'elle est ecrite ; un chapitre sans page est une erreur, qui remonte. Une validation de l'ancienne forme
//! (ecrite sans `chapitres_jusqu_a`, quand elle n'ecrivait ses pages que jusqu'au present) se reecrit dans la neuve a
//! l'ouverture qui suit la mise a jour, comme toute la compagnie (`apres_une_mise_a_jour`, `rouvrir`), ou a la
//! fabrication des bulletins de son mois (`prolonger_les_chapitres`). La DSN n'en ecrit aucune : son depot fabrique d'abord les bulletins qui manquent. Une
//! revalidation garde ou refait une page, jamais ne l'efface tant que son mois est un chapitre de l'engagement : elle
//! refait les chapitres que le changement touche (`ChapitresTouches`), et, d'un chapitre a l'autre, le compteur de
//! conges que la page d'avant tient pour celle d'apres (`conges_avant`).
//!
//! MODIFIER UN ENGAGEMENT VALIDE se fait d'un geste, dans une seule ecriture de la route : il repasse en saisie
//! (`modifier`), sa validation mise de cote (`precedente`), prend sa saisie nouvelle, la carte de son brouillon
//! (`stock::Ecrit::brouillon`, que l'ecran a ecrit case par case sans qu'il cesse d'etre valide), (`stock::poser_la_saisie`) et se
//! revalide aussitot ; la revalidation ne recalcule que les chapitres que le changement de sa saisie touche
//! (`chapitres_touches`), garde les autres tels qu'ils sont ecrits, et fait une version si quelque chose est parti sur
//! elle. Il ne reste jamais rouvert.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use droit::contexte::{IdSalarie, LuDeLaCompagnie};

use crate::calcul::Paie;
use crate::departs::{Depart, Departs, Envoi, Papier};
use crate::paie_ecrite::{FormeDePaie, PaieEcrite};
use crate::Avis;
use crate::saisie::{Carte, Champ, RangDansLeMois};
use crate::stock::{self, Objet, VersionDeLEngagement};
use crate::relire;
use crate::variables::VariablesDeLaCompagnie;
use droit::contexte::Contexte;
use socle::date::{Duree, EnMois, Jour, PeriodeOuverte};
use socle::mois::{Graphie, Mois};
use socle::paris::{InstantOuJour, Moment};
use socle::grandeurs::Montant;
use socle::echec::{refus, Echec, R};

// ------------------------------------------------------------------ ce qui est parti

/// Ce qui est parti de l'engagement `o` (`departs`), d'apres la cle de son salarie et son numero.
pub(crate) fn ses_departs<'a>(o: &Objet, departs: &'a Departs) -> &'a [Depart] {
    match (&o.carte().salarie, &o.carte().numero) {
        (Some(c), Some(n)) => departs.de(c, n),
        _ => &[],
    }
}

/// Les papiers partis a signer du contrat de l'engagement `o` (`Departs::papiers`).
fn ses_papiers<'a>(o: &Objet, departs: &'a Departs) -> &'a [Papier] {
    match (&o.carte().salarie, &o.carte().numero) {
        (Some(c), Some(n)) => departs.papiers(c, n),
        _ => &[],
    }
}

/// LE MOIS DU PRESENT : celui de l'horloge (`Contexte::aujourdhui` : la date du geste, la veille ou le jour). La
/// validation n'ecrit la paie d'aucun mois d'apres lui (`paies_a_valider`).
pub fn mois_present(ctx: &Contexte) -> Mois {
    ctx.aujourdhui.mois_civil()
}

/// JUSQU'OU VONT LES CHAPITRES D'UN ENGAGEMENT, devant le geste qui les donne (Leandre, 08/12/2026 : « quand on fabrique
/// un bulletin, on écrit les 12 mois suivants s'ils ne sont pas écrits ») : `stock::Validation::chapitres_jusqu_a`.
const DOUZE_MOIS: Duree<EnMois> = Duree::mois(12);

/// LES CHAPITRES SE PROLONGENT A LA FABRICATION DES BULLETINS DE `mois` : chaque engagement valide en cours ce mois-la
/// recoit ceux qui lui manquent jusqu'a douze mois apres lui (`DOUZE_MOIS`), et chacun sa page, calculee une fois et
/// ecrite, ou le refus de son calcul (`paies::Chapitre`), du plus ancien au plus recent ; ses chapitres ne reculent
/// jamais. Une validation de l'ancienne forme (`chapitres_jusqu_a` absent) s'y ecrit dans la neuve : sa limite se pose,
/// et chacun de ses chapitres sans page recoit la sienne (AGENTS, regle de travail 2). Chaque page se calcule comme la
/// validation la calcule, sous la validation de son engagement (`EnValidation`), qui tient les pages qu'elle vient de
/// calculer : aucun calcul d'ecran (`CommeLeurValidation`) n'y refait ses mois d'avant. Une marche : elle s'ecrit dans le
/// brouillon du geste qui l'appelle (`gestes::depart::fabriquer_documents`), ou chaque page ecrite se lit pour la
/// suivante. Refus : une panne ; rien n'est ecrit.
pub fn prolonger_les_chapitres(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<()> {
    let jusqu_a = mois.apres(DOUZE_MOIS)?;
    let brouillon = stock::Brouillon::au_besoin(&ctx.racine);
    for mut o in stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)? {
        let Some(v) = o.brut_mut().valide.as_mut() else { continue };
        let dernier = match v.chapitres_jusqu_a {
            Some(dernier) if dernier < jusqu_a => Some(dernier),
            Some(_) => continue,
            None => None,
        };
        v.chapitres_jusqu_a = Some(jusqu_a);
        stock::ecrire_a_sa_place(ctx, &mut o)?;
        let mut validation = EnValidation::ouverte(o.place, BTreeMap::new());
        for m in o.mois_couverts(jusqu_a)?.into_iter().filter(|m| dernier.is_none_or(|d| *m > d) && *m <= jusqu_a) {
            if crate::paies::chapitre(&ctx.racine, &o, m)?.is_none() {
                let c = crate::paies::Chapitre::du_calcul(calculer(ctx, &compagnie.sous(validation.clone()), &o, m), ctx.aujourdhui)?;
                validation = validation.avec(m, &c);
                crate::paies::poser(&ctx.racine, &o, m, Some(c))?;
            }
        }
    }
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(())
}

/// Quand les documents de `mois` de cet engagement sont partis (le premier envoi) ; `None` s'ils ne le sont pas.
fn documents_partis(siens: &[Depart], mois: Mois) -> Option<InstantOuJour> {
    siens.iter().find(|d| d.envoi == Envoi::Documents && d.mois == Some(mois)).map(|d| d.le)
}

// ------------------------------------------------------------------ les trois etats

/// Un engagement en saisie.
#[derive(Debug, Clone)]
pub struct EnSaisie {
    pub objet: Objet,
}

/// Un engagement valide : ses paies sont ecrites. Seul ce module en fait un.
#[derive(Debug, Clone)]
pub struct Valide {
    objet: Objet,
    le: Moment,
    /// La paie d'un mois qu'une validation en cours vient de calculer, ou son refus (`engagements_valides_du_mois`) :
    /// elle se lit en place de l'ecrite.
    en_cours: Option<(Mois, R<Arc<PaieEcrite>>)>,
}

/// Un engagement valide dont les documents du mois `mois` sont partis le `le`.
#[derive(Debug, Clone)]
pub struct Partis {
    valide: Valide,
    pub mois: Mois,
    pub le: InstantOuJour,
}

/// Ce qu'est un engagement pour un mois.
#[derive(Debug, Clone)]
pub enum Etat {
    EnSaisie(EnSaisie),
    Valide(Valide),
    Partis(Partis),
}

impl Valide {
    fn de(objet: Objet) -> Option<Valide> {
        let le = objet.brut.valide.as_ref()?.le;
        Some(Valide { objet, le, en_cours: None })
    }

    /// L'engagement tel qu'il est ecrit.
    pub fn objet(&self) -> &Objet {
        &self.objet
    }

    /// Le mois ou se lit sa paie presente pour ce qui est parti en `mois` (`mois_de_la_version`, sur sa validation).
    pub fn mois_de_sa_paie(&self, mois: Mois, catalogues: &R<Arc<droit::catalogue::Catalogues>>) -> R<Mois> {
        let v = self.objet.brut.valide.as_ref().ok_or_else(|| socle::echec::paie_illisible("valide"))?;
        mois_de_la_version(&self.objet, stock::Version::Presente(v), mois, catalogues)
    }

    /// Quand il a ete valide.
    pub fn le(&self) -> Moment {
        self.le
    }

    /// Le numero de sa version (1 tant qu'aucune modification n'a suivi un envoi) ; `None` pour une validation qui ne le
    /// porte pas (`a_revalider`).
    pub fn version(&self) -> Option<VersionDeLEngagement> {
        self.objet.brut.valide.as_ref()?.version
    }

    /// CE QUI PART SE LIT DANS LES VERSIONS : une validation sans son numero de version ou sans sa saisie ne dit pas ce
    /// qu'un envoi emporterait. Rien ne part d'elle et rien ne s'y relit : la phrase du refus ; `None` quand elle dit tout.
    pub fn a_revalider(&self, ctx: &Contexte) -> Option<String> {
        a_revalider(ctx, &self.objet, stock::Version::Presente(self.objet.brut.valide.as_ref()?))
    }

    /// Ses versions passees, de la plus ancienne a la plus recente.
    pub fn versions(&self) -> &[stock::VersionPassee] {
        &self.objet.brut.versions
    }

    /// La version `n`, passee ou presente, telle que l'engagement l'ecrit (sa saisie) ; ses paies se lisent par
    /// `paie_ecrite_de_la_version`.
    pub fn version_numero(&self, n: VersionDeLEngagement) -> Option<stock::Version<'_>> {
        match &self.objet.brut.valide {
            Some(v) if v.version == Some(n) => Some(stock::Version::Presente(v)),
            _ => self.versions().iter().find(|v| v.version == n).map(stock::Version::Passee),
        }
    }

    /// La page de `mois` (`PaieEcrite`), si elle est ecrite ; une page qui ne se lit pas, ou le refus ecrit a sa place
    /// (`paies::Chapitre`), se refuse.
    pub fn paie_ecrite(&self, racine: &Path, mois: Mois) -> R<Option<Arc<PaieEcrite>>> {
        match &self.en_cours {
            Some((m, p)) if *m == mois => p.clone().map(Some),
            _ => Ok(crate::paies::presente(racine, &self.objet, mois)?),
        }
    }

    /// LA PAGE DE `mois`, EXIGEE : celle que sa validation a ecrite (`paie_ecrite`) ; une page qui ne se lit pas, ou le
    /// refus ecrit a sa place, se refuse, et une page qui manque est a recalculer (`page_a_recalculer`).
    pub fn page_ecrite(&self, racine: &Path, mois: Mois) -> R<Arc<PaieEcrite>> {
        self.paie_ecrite(racine, mois)?.ok_or_else(|| page_a_recalculer(mois))
    }

    /// CE QUE SA PAIE DE `mois` APPORTE A L'ANNEE (`annee::ApportALAnnee`), sans relire sa page : celui de la page que sa
    /// validation en cours vient de calculer, sinon celui que le fichier des apports du mois tient (`paies::apport`).
    /// Rien d'ecrit (une page d'avant la mise a jour, ou pas de chapitre) : la page est a recalculer
    /// (`page_a_recalculer`) ; un chapitre refuse rend son refus.
    fn apport(&self, racine: &Path, mois: Mois) -> R<crate::annee::ApportALAnnee> {
        let apport = match &self.en_cours {
            Some((m, p)) if *m == mois => p.clone()?.annee.clone(),
            _ => crate::paies::apport(racine, &self.objet, mois)?,
        };
        apport.ok_or_else(|| page_a_recalculer(mois))
    }

    /// LA PAIE DE `mois` DE L'ENGAGEMENT VALIDE : ce que lit ce qui fabrique un document, telle qu'elle est ecrite. La
    /// validation a ecrit la page de chacun de ses chapitres (`Objet::a_son_chapitre`), et une validation de l'ancienne
    /// forme se reecrit dans la neuve a l'ouverture qui suit la mise a jour (`apres_une_mise_a_jour`) : une page qui manque
    /// est une erreur, qui remonte. `data` : la saisie du mois (`Stock::vue_du_mois`), `i` : le rang de l'engagement dans
    /// cette saisie.
    pub fn paie(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois, i: RangDansLeMois) -> R<Paie> {
        socle::compteurs::compter(socle::compteurs::Compteur::PaiesValideesRelues);
        let mois = data.mois;
        let x = self.page_ecrite(&ctx.racine, mois)?;
        let une = relire::saisie_d_un_engagement(data, i)?;
        Ok(paie_sur_son_ecrite(relire::paies(ctx, compagnie, &une, &[&x.paie])?.pop().ok_or_else(|| socle::echec::paie_illisible("paie"))?, &x))
    }
}

/// La paie relue `paie`, avec ce que sa paie ecrite `x` porte a cote d'elle : son prelevement, ses compteurs de conges,
/// le numero de son bulletin.
fn paie_sur_son_ecrite(mut paie: Paie, x: &PaieEcrite) -> Paie {
    let p = paie.ecrire();
    p.pas = x.pas.clone();
    p.conges = x.conges.clone();
    p.conges_avant = x.conges_avant.clone();
    p.numero_bulletin = x.bulletin.clone();
    paie
}

/// LES NUMEROS DES DOCUMENTS QUI PARTENT, ecrits dans la paie de `mois` de l'engagement du salarie `cle` au contrat
/// `numero` (`Stock::du_contrat`, ou qu'il soit ecrit) : le numero de son bulletin, le premier N CE de son certificat.
/// Ils se relisent ensuite (`numeros_ecrits`) : un document reparti a l'identique garde ses numeros. Une paie deja
/// numerotee ne change pas de numero.
pub fn poser_numeros_des_documents(ctx: &Contexte, mois: Mois, cle: &IdSalarie, numero: &crate::numeros::NumeroContrat, bulletin: Option<&crate::numeros::NumeroDeBulletin>, ce: Option<crate::numeros::NumeroDeCertificat>) -> R<()> {
    let racine = &ctx.racine;
    let o = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(cle, numero)?.ok_or_else(|| socle::refus!("{} : pas d'engagement de {} au contrat {}", mois, cle, numero))?;
    // Un versement de rappels d'un contrat fini garde le numero de son bulletin dans son entree ; il n'a pas de certificat.
    if let Some(mut v) = crate::paies::versement(racine, &o, mois)?.filter(|_| o.est_valide()) {
        if let (Some(fait), Some(b)) = (v.valide.as_mut(), bulletin) {
            if fait.bulletin.is_none() {
                fait.bulletin = Some(b.clone());
                crate::paies::poser_le_versement(racine, &o, mois, Some(v))?;
            }
        }
        return Ok(());
    }
    let Some(mut p) = crate::paies::presente(racine, &o, mois)?.filter(|_| o.est_valide()).map(|p| (*p).clone()) else {
        return Err(socle::refus!("{} : l'engagement de {} au contrat {} n'a pas de paie validée", mois, cle, numero));
    };
    let mut change = false;
    if let Some(b) = bulletin.filter(|_| p.bulletin.is_none()) {
        p.bulletin = Some(b.clone());
        change = true;
    }
    if let Some(n) = ce.filter(|_| p.ce.is_none()) {
        p.ce = Some(n);
        change = true;
    }
    if change {
        crate::paies::poser(racine, &o, mois, Some(crate::paies::Chapitre::Page(p)))?;
    }
    Ok(())
}

impl Partis {
    /// L'engagement valide dont les documents sont partis.
    pub fn valide(&self) -> &Valide {
        &self.valide
    }
}

impl Etat {
    /// L'engagement tel qu'il est ecrit.
    pub fn objet(&self) -> &Objet {
        match self {
            Etat::EnSaisie(e) => &e.objet,
            Etat::Valide(v) => &v.objet,
            Etat::Partis(p) => &p.valide.objet,
        }
    }

    /// L'engagement valide, qu'il soit parti ou non ; `None` en saisie.
    pub fn valide(&self) -> Option<&Valide> {
        match self {
            Etat::EnSaisie(_) => None,
            Etat::Valide(v) => Some(v),
            Etat::Partis(p) => Some(&p.valide),
        }
    }

    /// La paie ecrite de `mois` de l'engagement valide (`Valide::paie_ecrite`) ; `None` en saisie.
    pub fn paie_ecrite(&self, racine: &Path, mois: Mois) -> R<Option<Arc<PaieEcrite>>> {
        match self.valide() {
            Some(v) => v.paie_ecrite(racine, mois),
            None => Ok(None),
        }
    }
}

/// Le contrat de l'engagement `o` a-t-il ete signe hors du logiciel (`crate::signe_ailleurs_de`) ? Ce qui ne se lit pas
/// se refuse.
pub fn signe_ailleurs(ctx: &Contexte, o: &Objet) -> R<bool> {
    let c = o.carte();
    let nat = c.nature_lue()?;
    let salarie = c.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    // Un engagement sans debut n'a pas de contrat.
    let signe = crate::debut_brut(&o.brut).map(|debut| crate::signe_ailleurs_de(&ctx.lu, &nat, salarie, debut, c.numero.as_ref(), o.fichier, c.commence_par_une_alternance()));
    Ok(signe.transpose()?.is_some_and(|oui| oui))
}

/// Qui est l'engagement `o`, pour une phrase de l'ecran : « MARTIN Lou (contrat du 20/11/2026) » (`crate::salarie_nomme`).
pub fn qui_de(ctx: &Contexte, o: &Objet) -> String {
    let qui = crate::salarie_nomme(ctx, o.carte().salarie.as_ref());
    match crate::debut_brut(&o.brut) {
        Some(j) => format!("{} (contrat du {})", qui, j.jj_mm_aaaa()),
        None => qui,
    }
}

/// Ce qu'est l'engagement `o` pour le mois `mois`, tel qu'il est ecrit.
fn etat(o: Objet, mois: Mois, departs: &Departs) -> Etat {
    let parti = documents_partis(ses_departs(&o, departs), mois);
    match Valide::de(o.clone()) {
        None => Etat::EnSaisie(EnSaisie { objet: o }),
        Some(v) => match parti {
            Some(le) => Etat::Partis(Partis { valide: v, mois, le }),
            None => Etat::Valide(v),
        },
    }
}

/// L'ENGAGEMENT VALIDE DU CONTRAT `numero` DE `salarie`, ou qu'il soit ecrit (`Stock::du_contrat`) ; `None` : aucun
/// engagement ne porte ce contrat, ou il n'est pas valide (en saisie, non actif).
pub fn valide_du_contrat(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> R<Option<Valide>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero)?.and_then(Valide::de))
}

/// LA LECTURE DE L'ENGAGEMENT VALIDE : l'etat de chaque engagement que `mois` montre, dans l'ordre de l'ecran, tel qu'il
/// est ecrit, d'apres ce qui est parti (`departs`, que la couche du dessus lit). C'est le seul chemin vers une paie
/// validee : l'ecran, les exports, les declarations, les documents et les envois lisent tous par ici, et lisent la paie
/// telle que sa validation l'a ecrite ; rien ne s'y recalcule.
pub fn tels_qu_ecrits(ctx: &Contexte, mois: Mois, departs: &Departs) -> R<Vec<Etat>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)?.into_iter().map(|o| etat(o, mois, departs)).collect())
}

/// Ce qui manque a la validation (ou a la version ecrite) `v` de `o` pour qu'un envoi en parte et qu'on y relise ce qui
/// est parti, dit en une phrase ; `None` quand rien ne manque.
fn a_revalider(ctx: &Contexte, o: &Objet, v: stock::Version) -> Option<String> {
    let mut manque = Vec::new();
    if v.numero().is_none() {
        manque.push("son numéro de version".to_string());
    }
    if v.saisie().is_none() {
        manque.push("sa saisie".to_string());
    }
    (!manque.is_empty()).then(|| {
        format!(
            "{} : sa validation ne porte pas {}. Cet engagement est à revalider : ouvrir sa carte, puis « Modifier l'engagement » ; rien n'est écrit.",
            qui_de(ctx, o),
            manque.join(", ni ")
        )
    })
}

/// Pour chaque engagement que `mois` montre, dans l'ordre de l'ecran : est-il valide ? Ne lit aucune paie : ce que
/// comptent l'accueil et le bilan d'un mois.
pub fn valides_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<bool>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)?.iter().map(Objet::est_valide).collect())
}

/// La paie ecrite de `mois` de l'engagement du salarie `cle` (la cle de sa fiche) au contrat `numero`, lue par
/// `tels_qu_ecrits` ; `None` s'il n'est pas valide ou n'a pas de paie ecrite pour ce mois.
pub fn paie_ecrite_de(ctx: &Contexte, mois: Mois, cle: &IdSalarie, numero: &crate::numeros::NumeroContrat, departs: &Departs) -> R<Option<PaieEcrite>> {
    for e in tels_qu_ecrits(ctx, mois, departs)? {
        let o = e.objet();
        if o.carte().salarie.as_ref() == Some(cle) && o.carte().numero.as_ref() == Some(numero) {
            if let Some(p) = e.paie_ecrite(&ctx.racine, mois)? {
                return Ok(Some((*p).clone()));
            }
        }
    }
    Ok(None)
}

/// CE QUI PEUT PARTIR DE `mois` : sa saisie reduite aux engagements valides (dans l'ordre de l'ecran), et la paie ecrite
/// de chacun, au meme rang. Un engagement en saisie n'y est pas : aucun document ne part de lui. `None` : aucune saisie.
pub fn validees_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>)>> {
    crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.aucun_abime(mois, None)?;
    validees_du_mois_parmi(ctx, compagnie, mois, departs, &|_| true)
}

/// `validees_du_mois`, reduite aux engagements valides que `garder` retient : la paie d'un engagement que l'appelant ne
/// lit pas ne se relit pas, et un engagement dont rien ne se lit plus n'est pas des siens.
pub fn validees_du_mois_parmi(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, garder: &dyn Fn(&Valide) -> bool) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>)>> {
    Ok(validees_lues(ctx, compagnie, mois, departs, garder, Lire::TouteLaPaie)?.map(|(data, paies, _)| (data, paies)))
}

/// DE QUI UN ACTE LIT LES PAIES DU MOIS : chaque acte le dit.
#[derive(Clone, Copy)]
pub enum DeQui<'a> {
    /// Tous ensemble : ce qui part vaut pour tout le mois (une DSN), une seule paie qui ne se lit pas le refuse.
    TousEnsemble,
    /// De ces salaries seuls (un contrat, un avenant, une attestation) : la paie d'un autre ne se lit pas, et ne l'empeche pas.
    DeCeuxCi(&'a dyn Fn(&IdSalarie) -> bool),
}

/// Les paies validees de `mois` que `de` lit (`validees_du_mois_parmi`).
pub fn validees_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, de: DeQui) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>)>> {
    match de {
        DeQui::TousEnsemble => validees_du_mois(ctx, compagnie, mois, departs),
        DeQui::DeCeuxCi(siens) => {
            crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.aucun_abime(mois, Some(siens))?;
            validees_du_mois_parmi(ctx, compagnie, mois, departs, &|v| v.objet().carte().salarie.as_ref().is_some_and(siens))
        }
    }
}

/// `validees_du_mois`, pour ce qui fait partir les documents de chaque salarie a part (l'apercu, l'envoi, l'impression,
/// le dossier d'un salarie) : le chapitre refuse d'un salarie se met de cote (`PaieDeCote`) et ne ferme pas les
/// documents des autres (« la case d'un salarie ne ferme pas le mois des autres »). Reduite aux engagements valides que
/// `garder` retient : la paie d'un engagement que l'appelant ne lit pas ne se relit pas.
pub fn validees_du_mois_et_de_cote(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, garder: &dyn Fn(&Valide) -> bool) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>, Vec<PaieDeCote>)>> {
    validees_lues(ctx, compagnie, mois, departs, garder, Lire::CeQuiSeLit)
}

/// LES ENGAGEMENTS VALIDES DE `mois`, SANS LEUR PAIE : la saisie reduite aux engagements valides, dans l'ordre de
/// l'ecran, pour ce qui ne lit pas la paie (une DPAE, une demande de taux de PAS). `None` : aucune saisie.
pub fn saisie_des_valides(ctx: &Contexte, mois: Mois, departs: &Departs) -> R<Option<crate::saisie::VueDuMois>> {
    let etats = tels_qu_ecrits(ctx, mois, departs)?;
    let Some(data) = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)? else { return Ok(None) };
    let mut gardes = Vec::new();
    for (i, e) in RangDansLeMois::de_chacun(&etats) {
        if e.valide().is_some() {
            gardes.push(i.dans(&data.engagements).cloned().ok_or_else(|| socle::echec::paie_illisible("engagements"))?);
        }
    }
    Ok(Some(crate::saisie::VueDuMois { engagements: gardes, ..data }))
}

/// Ce que lit `validees_lues` d'une paie qui ne se calcule pas faute d'une case : ce qui la fabrique (son bulletin, sa
/// DSN, ses documents) refuse avec elle (`TouteLaPaie`) ; ce qui ne fait que regarder les paies du mois (un etat, le cout
/// de l'annee : `verses_du_mois`) la met de cote, la dit (`PaieDeCote`), et lit les autres (`CeQuiSeLit`).
#[derive(Clone, Copy, PartialEq)]
enum Lire {
    TouteLaPaie,
    CeQuiSeLit,
}

/// `validees_du_mois_parmi`, et les paies mises de cote (`Lire::CeQuiSeLit`) : celle d'un engagement valide dont le
/// chapitre est ecrit refuse (`Echec::refuse_un_chapitre`) n'entre ni dans la saisie rendue ni dans les paies, et se dit
/// a part ; une panne remonte. Rien ne s'y calcule : chaque paie se lit telle qu'elle est ecrite (`Valide::paie`). Ce qui
/// lit toute la paie (`Lire::TouteLaPaie`) refuse avec le chapitre refuse, en nommant son salarie.
fn validees_lues(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, garder: &dyn Fn(&Valide) -> bool, lire: Lire,
) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>, Vec<PaieDeCote>)>> {
    let etats = tels_qu_ecrits(ctx, mois, departs)?;
    let stock = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // UNE CARTE VALIDEE QUI NE SE LIT PAS, OU A REFAIRE (`stock::Stock::attendues_du_mois`) : ce qui fabrique les paies du mois refuse avec elle,
    // en la nommant ; ce qui les regarde la met de cote et lit les autres.
    if lire == Lire::TouteLaPaie {
        stock.les_fichiers_se_lisent_jusqu_a(mois)?;
    }
    let mut de_cote = Vec::new();
    // Un engagement dont rien ne se lit plus (`stock::EngagementAbime`) se dit a chaque mois ou il peut avoir sa paie : rien
    // ne dit s'il est de ceux qu'on garde.
    if lire == Lire::CeQuiSeLit {
        de_cote.extend(stock.abimes_du_mois(mois).map(|(m, a)| PaieDeCote {
            mois,
            salarie: a.salarie(),
            spectacle: None,
            etablissement: None,
            numero: None,
            dates: None,
            qui: a.qui(m),
            pourquoi: PourquoiDeCote::Calcul(a.refus(m).phrase),
        }));
    }
    for c in stock.attendues_du_mois(mois)? {
        if Valide::de(c.objet.clone()).is_some_and(|v| garder(&v)) {
            if lire == Lire::TouteLaPaie {
                return Err(c.refus_pour(&ctx.lu, mois));
            }
            de_cote.push(PaieDeCote {
                mois,
                salarie: c.objet.carte().salarie.clone(),
                spectacle: c.objet.carte().spectacle.clone(),
                etablissement: c.objet.carte().etablissement.clone(),
                numero: c.objet.carte().numero.clone(),
                // Ses dates ne se lisent pas toujours : c'est ce qui la refuse.
                dates: contrat_du_mois(&c.objet, mois, &ctx.lu.catalogues).ok().flatten(),
                qui: qui_de(ctx, &c.objet),
                pourquoi: PourquoiDeCote::Calcul(c.refus.phrase.clone()),
            });
        }
    }
    let Some(data) = stock.vue_du_mois(mois)? else { return Ok(None) };
    let mut gardes = Vec::new();
    let mut paies = Vec::new();
    for (i, e) in RangDansLeMois::de_chacun(&etats) {
        let Some(v) = e.valide().filter(|v| garder(v)) else { continue };
        let de_cote_pour = |pourquoi: &Echec| -> R<PaieDeCote> {
            Ok(PaieDeCote {
                mois,
                salarie: v.objet.carte().salarie.clone(),
                spectacle: v.objet.carte().spectacle.clone(),
                etablissement: v.objet.carte().etablissement.clone(),
                numero: v.objet.carte().numero.clone(),
                dates: contrat_du_mois(&v.objet, mois, &ctx.lu.catalogues)?,
                qui: qui_de(ctx, &v.objet),
                pourquoi: PourquoiDeCote::Calcul(pourquoi.phrase.clone()),
            })
        };
        let paie = match v.paie(ctx, compagnie, &data, i) {
            Ok(p) => p,
            // Le refus ecrit de son chapitre, ou son calcul qui tourne en rond, reste sur sa carte.
            Err(pourquoi) if lire == Lire::CeQuiSeLit && pourquoi.reste_sur_sa_paie() => {
                de_cote.push(de_cote_pour(&pourquoi)?);
                continue;
            }
            // Ce qui le fabrique refuse en nommant son salarie.
            Err(pourquoi) if pourquoi.refuse_un_chapitre() => return Err(pourquoi.reformuler(|p| format!("{} : {}", qui_de(ctx, &v.objet), p))),
            Err(pourquoi) => return Err(pourquoi),
        };
        paies.push(paie);
        gardes.push(i.dans(&data.engagements).cloned().ok_or_else(|| socle::echec::paie_illisible("engagements"))?);
    }
    Ok(Some((crate::saisie::VueDuMois { engagements: gardes, ..data }, paies, de_cote)))
}

/// UNE PAIE DU MOIS MISE DE COTE PAR CE QUI REGARDE LES PAIES DU MOIS (`verses_du_mois` : un etat, le cout de l'annee) :
/// elle ne se compte pas, et se dit sur son contrat, sans refuser les autres (« Le logiciel est doux »). Ce qui fabrique
/// cette paie (son bulletin, sa DSN) refuse avec elle, et le dit la ou on en a besoin.
#[derive(Debug, Clone, PartialEq)]
pub struct PaieDeCote {
    pub mois: Mois,
    /// Le salarie du contrat (la cle de sa fiche) ; `None` : l'engagement ne le dit pas. Un calcul d'un salarie qui a
    /// besoin de cette paie refuse pour lui seul, en la nommant.
    pub salarie: Option<IdSalarie>,
    /// Le spectacle de la paie (la cle de sa fiche) ; `None` : rien ne le designe (un permanent, une paie reprise dont
    /// aucune fiche ne porte le spectacle). Le cout de ce spectacle la dit.
    pub spectacle: Option<droit::contexte::IdSpectacle>,
    /// L'etablissement que son contrat dit ; `None` : il n'en dit pas, il est rattache au siege
    /// (`droit::bareme::est_de_l_etablissement`). Ce qui lit les paies d'un etablissement ne la voit que si elle est des
    /// siennes. Une reprise que la paie d'ici paie aussi (`PourquoiDeCote::PayeeDeuxFois`) porte celui de la paie d'ici.
    pub etablissement: Option<droit::fiche::Nic>,
    /// Le numero du contrat qu'elle paie ; `None` : rien ne le dit. Une reprise que cette paie d'ici paie aussi ne se
    /// compte pas, la paie d'ici fait foi (`IdentiteDePaie::payee_par`, `paies_du_mois_de`, `PourquoiDeCote::PayeeDeuxFois`).
    pub numero: Option<crate::numeros::NumeroContrat>,
    /// Les dates qu'elle paie : d'une paie d'ici, le contrat de son engagement du mois (`contrat_du_mois`) ; d'une
    /// reprise, ce que sa piece dit (`importe::PaieVersee::periode`). `None` : rien ne les dit, ou elles ne se lisent pas.
    /// Une paie d'ici mise de cote faute d'une case paie son mois : une reprise qu'elle paie aussi ne se compte pas
    /// (`identite_d_ici`, `IdentiteDePaie::payee_par`).
    pub dates: Option<PeriodeOuverte>,
    /// Le contrat, tel qu'une phrase le nomme (`qui_de`).
    pub qui: String,
    pub pourquoi: PourquoiDeCote,
}

/// Pourquoi une paie est mise de cote (`PaieDeCote`).
#[derive(Debug, Clone, PartialEq)]
pub enum PourquoiDeCote {
    /// Une paie reprise d'un contrat dont la nature reste a dire (`importe::Importe::a_dire`) : une nature ne se devine
    /// pas (regle 6), ce qui a ete verse ne se range sous aucune. `chiffres` : ce que ses pieces et la compagnie disent de
    /// ce qui a ete verse (`importe::PaieVersee::chiffres`) ; un etat que la nature ne change pas les compte
    /// (`PaieDeCote::chiffres`).
    NatureADire { chiffres: ChiffresDUneReprise },
    /// Une paie d'un engagement valide qui ne se calcule pas faute d'une case : la phrase du refus du calcul, qui nomme la
    /// case et ou elle se dit.
    Calcul(String),
    /// Une paie reprise d'un mois et d'un contrat qu'une paie d'ici paie aussi (`IdentiteDePaie::payee_par`) : la paie d'ici se compte,
    /// la reprise se dit (comme `LuDUnMois::versees`, qui ne la lit pas).
    PayeeDeuxFois,
    /// Une paie d'ici dont on ne sait pas lire ce que la DSN du mois a declare ou s'il se corrige ailleurs : la phrase
    /// du refus (`verses_du_mois`).
    NonLue(String),
    /// Un ecart que la DSN du mois porte pour un contrat de `origine` et qui ne se calcule pas : la phrase du refus (un
    /// trop-verse sans taux d'origine dit celle de la DSN, `phrase_sans_taux_d_origine`). Sa paie est son mois porteur.
    Ecart { origine: Mois, phrase: String },
}

/// LES CHIFFRES D'UNE PAIE REPRISE QUE LISENT LES MONTANTS DE L'ANNEE (la taxe sur les salaires et la PEEC de la DSN de
/// decembre, le solde de la taxe d'apprentissage d'avril, la contribution supplementaire de mars), tels que ses pieces les
/// disent, et, pour le brut, la compagnie quand elles le taisent (`importe::PaieVersee::chiffres`). Le seul porteur des
/// chiffres d'une reprise, rangee ou non (`RepriseDeLAnnee`, `PourquoiDeCote::NatureADire`) : chaque montant de l'annee y
/// prend le sien. Ce qu'ils taisent est vide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChiffresDUneReprise {
    /// Le salaire brut (`PaieVersee::brut_lu`).
    pub brut: Option<Montant>,
    /// L'abattement que son bulletin imprime (`PaieVersee::abattement`, en pourcent) : la deduction forfaitaire specifique
    /// que l'ancien logiciel a appliquee. Vide : il n'en imprime pas, et la paie n'a pas d'abattement.
    pub abattement: Option<socle::grandeurs::Taux>,
    /// L'assiette de la CSG que son bulletin imprime, sinon celle que sa DSN deposee declare (bloc 78, code 04)
    /// (`PaieVersee::base_csg`, comme sa paie rangee).
    pub base_csg: Option<Montant>,
    /// La base brute deplafonnee (bloc 78, code 03) que sa DSN deposee declare.
    pub base_brute_deplafonnee: Option<Montant>,
    /// L'assiette de la taxe d'apprentissage que sa DSN deposee declare (bloc 81, cotisation 130).
    pub assiette_taxe_apprentissage: Option<Montant>,
}

impl ChiffresDUneReprise {
    /// L'ASSIETTE DES COTISATIONS DE SECURITE SOCIALE, la base 03 que la DSN declare : celle que sa DSN deposee declare
    /// (abattue, s'il y a lieu, par l'ancien logiciel) ; sinon son brut, que le bareme declare sous la base 03
    /// (`cotisations_dsn`, `base78` « brut »), abattu de la deduction forfaitaire specifique que son bulletin imprime
    /// (`abattement` : arrete du 4 septembre 2025, art. 9 ; « les bases 02, 03 [...] sont
    /// abattues », `atelier/reference/sources/dfs/LISEZ-MOI.md`, « La DSN »). Ce que lisent la PEEC (« le montant des
    /// salaires payés [...] entendu au sens des règles prévues aux chapitres Ier et II du titre IV du livre II du code de
    /// la sécurité sociale », BOFiP BOI-TPS-PEEC-20, § 1,
    /// `atelier/reference/sources/bofip/BOI-TPS-TS-30-et-PEEC-extrait-bloc-44.md`) et la taxe d'apprentissage, assise
    /// sur elle et majoree apres l'abattement (lettre circulaire Acoss 2013-019, annexe 1, R6,
    /// `atelier/reference/sources/majoration-caisses-conges/acoss-lettre-circulaire-2013-019-20130328.txt` l. 1880-1894 ;
    /// `RepriseDeLAnnee`, `dsn::assiettes_de_l_annee`). Un comedien abattu de 25 %, 1 000 € de brut : 750 €.
    /// INFERENCE, ecrite comme telle : ni l'assiette minimum (R. 242-1, al. 6, que R6 rappelle) ni la limite annuelle de
    /// l'abattement (7 600 €) ne se lisent sur une paie reprise ; le brut abattu au taux imprime les ignore. Vide : ni la
    /// base ni le brut ne sont dits.
    pub fn assiette_securite_sociale(&self) -> Option<Montant> {
        if let Some(b) = self.base_brute_deplafonnee {
            return Some(b);
        }
        let brut = self.brut?;
        Some(match self.abattement {
            Some(t) => (brut - brut.fois_taux(t)).au_centime(),
            None => brut,
        })
    }
}

/// UNE PAIE REPRISE TELLE QUE LA LISENT LES MONTANTS DE L'ANNEE d'un etablissement (le bloc 44 de la DSN de decembre, le
/// solde de la taxe d'apprentissage d'avril, la contribution supplementaire a l'apprentissage de mars :
/// `dsn::paies_de_l_annee`), rangee ou dont la nature reste a dire : son contrat (sa nature, son motif de recours), ses
/// chiffres (`ChiffresDUneReprise`), et ce qui dit si son contrat est declare a la caisse des Conges Spectacles
/// (`caisse_conges`). Rien de plus : elle ne passe pas par sa paie rangee (`importe::Importe::paie`), dont ces montants
/// ne lisent rien. Ce que la paie rangee refuse (un debut de contrat que rien ne dit, le bareme du contrat) ne les ferme
/// donc pas ; chacun refuse ce qu'il lit et qui lui manque, en le nommant.
#[derive(Debug, Clone)]
pub struct RepriseDeLAnnee {
    pub mois: Mois,
    /// Le salarie du contrat (la cle de sa fiche) ; `None` : l'engagement ne le dit pas.
    pub salarie: Option<IdSalarie>,
    /// Le contrat, tel qu'une phrase le nomme (`qui_de`).
    pub qui: String,
    /// Sa nature (`importe::Importe::nature`) ; `None` : elle reste a dire.
    pub nature: Option<droit::natures::NatureDeContrat>,
    /// Son motif de recours (`importe::Importe::motif_recours`) ; `None` : personne ne le dit.
    pub motif_recours: Option<droit::natures::MotifDeRecours>,
    pub chiffres: ChiffresDUneReprise,
    importe: crate::importe::Importe,
}

impl RepriseDeLAnnee {
    /// La paie `p` de l'engagement importe `i`, versee en `mois`.
    pub fn lue(ctx: &Contexte, mois: Mois, i: &crate::importe::Importe, p: &crate::importe::PaieVersee) -> R<RepriseDeLAnnee> {
        Ok(RepriseDeLAnnee {
            mois,
            salarie: i.objet().carte().salarie.clone(),
            qui: qui_de(ctx, i.objet()),
            nature: i.nature(),
            motif_recours: i.motif_recours(),
            chiffres: p.chiffres()?,
            importe: i.clone(),
        })
    }

    /// SON CONTRAT EST-IL DECLARE A LA CAISSE DES CONGES SPECTACLES ? Sa nature `nat` le dit, avec, pour un CDD de droit
    /// commun, le metier de son salarie et la duree du contrat (`droit::caisse_conges::affilie`, la seule regle, que la
    /// paie rangee lit aussi : `importe::Importe::paie`). Ce qui le decide et que rien ne dit se refuse en le nommant :
    /// le debut d'un contrat que ni l'engagement ni la paie ne disent, quand la regle le lit.
    pub fn caisse_conges(&self, ctx: &Contexte, nat: &droit::natures::Nature) -> R<bool> {
        let ctx = ctx.du_mois(self.mois)?;
        let cle = self.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
        // Une paie importee : ce que l'ancien logiciel a declare, son metier par son code declare (comme `Importe::paie`).
        let sal = crate::calcul::convention_de_l_employeur(&ctx, droit::fiche::SalarieDuContrat::sans_carte(crate::fiche_du_salarie(&ctx, cle)?));
        if !droit::caisse_conges::personnel_du_spectacle(nat, &sal)? {
            return Ok(false);
        }
        let p = self.importe.paies().get(&self.mois).ok_or_else(|| socle::refus!("{} : aucune paie reprise en {}", self.qui, self.mois))?;
        let Some(contrat) = self.importe.contrat_de_la_paie(p)? else {
            return Err(socle::refus!(
                "{} : ni l'engagement ni sa paie {} ne disent le début du contrat, dont la durée dit s'il est déclaré à la caisse des Congés Spectacles",
                self.qui,
                socle::texte::de(&self.mois.libelle(Graphie::Accentuee))
            ));
        };
        droit::caisse_conges::affilie(nat, &sal, &contrat)
    }
}

impl PaieDeCote {
    /// L'identite d'une paie d'ici mise de cote faute d'une case (`IdentiteDePaie::d_ici`) ; `None` : une reprise, un
    /// engagement qui ne dit pas son salarie, ou un contrat du mois qui ne se lit pas (il ne compte pas pour « paye ici »).
    pub fn identite_d_ici(&self) -> Option<IdentiteDePaie> {
        let (PourquoiDeCote::Calcul(_) | PourquoiDeCote::NonLue(_)) = self.pourquoi else { return None };
        Some(IdentiteDePaie::d_ici(self.salarie.clone()?, self.numero.clone(), self.dates?, self.mois))
    }

    /// LA PAIE DE `mois` DE L'ENGAGEMENT `o` MISE DE COTE (`pourquoi`), sur son contrat : son salarie, son spectacle, son
    /// etablissement, son numero et les dates de son contrat du mois (`contrat_du_mois` ; qui ne se lisent pas restent
    /// vides quand le refus dit un manque, `Echec::dit_un_manque` ; une panne remonte).
    fn de_l_objet(ctx: &Contexte, o: &Objet, mois: Mois, pourquoi: PourquoiDeCote) -> R<PaieDeCote> {
        let dates = match contrat_du_mois(o, mois, &ctx.lu.catalogues) {
            Ok(d) => d,
            Err(e) if !e.dit_un_manque() => return Err(e),
            Err(_) => None,
        };
        Ok(PaieDeCote {
            mois,
            salarie: o.carte().salarie.clone(),
            spectacle: o.carte().spectacle.clone(),
            etablissement: o.carte().etablissement.clone(),
            numero: o.carte().numero.clone(),
            dates,
            qui: qui_de(ctx, o),
            pourquoi,
        })
    }

    /// Ce qu'elle paie se compte-t-il deja, par une paie d'ici du meme contrat le meme mois (`PayeeDeuxFois`) ? Elle ne
    /// change alors aucun montant ni aucun jugement de l'annee : la paie d'ici fait foi, c'est elle que la compagnie a
    /// declaree. Elle se dit dans les etats (`phrase`), elle ne bloque rien.
    pub fn comptee_ici(&self) -> bool {
        matches!(self.pourquoi, PourquoiDeCote::PayeeDeuxFois)
    }

    /// LES CHIFFRES QU'ELLE PORTE ET QUI COMPTENT : ceux d'une reprise dont seule la nature reste a dire. Un etat dont le
    /// montant ne depend pas de la nature du contrat la compte comme une reprise rangee : la taxe sur les salaires
    /// (« l'ensemble des rémunérations versées », BOFiP BOI-TPS-TS-30, § 110 ; extrait dans
    /// `atelier/reference/sources/bofip/BOI-TPS-TS-30-et-PEEC-extrait-bloc-44.md`), comme la DSN de decembre la compte
    /// (`RepriseDeLAnnee`). Aucun autre : une reprise que la paie d'ici paie aussi ne compte pas, et une paie d'ici qui ne
    /// se calcule pas n'a pas de chiffres.
    pub fn chiffres(&self) -> Option<&ChiffresDUneReprise> {
        match &self.pourquoi {
            PourquoiDeCote::NatureADire { chiffres } => Some(chiffres),
            PourquoiDeCote::Calcul(_) | PourquoiDeCote::PayeeDeuxFois | PourquoiDeCote::NonLue(_) | PourquoiDeCote::Ecart { .. } => None,
        }
    }

    /// Ce qui lui manque, en une phrase courte, sans nommer le contrat : ce que la ligne de son salarie en dit.
    pub fn manque(&self) -> String {
        match &self.pourquoi {
            PourquoiDeCote::NatureADire { .. } => format!("la nature de son contrat reste à dire ({})", crate::importe::OU_DIRE_LE_CONTRAT),
            PourquoiDeCote::Calcul(phrase) => format!("elle ne se calcule pas : {}", phrase.trim_end_matches('.')),
            PourquoiDeCote::PayeeDeuxFois => "elle est déjà payée dans ce logiciel".to_string(),
            PourquoiDeCote::NonLue(phrase) | PourquoiDeCote::Ecart { phrase, .. } => format!("elle ne se lit pas : {}", phrase.trim_end_matches('.')),
        }
    }

    /// Ce que la lecture en dit, sans nommer le contrat : « sa paie de juillet 2026 n'est pas comptée, … » ; une reprise
    /// deja payee ici, ce que l'import en dit (`phrase_deja_payee_ici`) : « janvier 2026 est déjà payé dans ce logiciel ».
    pub fn non_comptee(&self) -> String {
        let quelle = match self.pourquoi {
            PourquoiDeCote::NatureADire { .. } => "sa paie reprise",
            PourquoiDeCote::Calcul(_) | PourquoiDeCote::NonLue(_) => "sa paie",
            PourquoiDeCote::PayeeDeuxFois => return phrase_deja_payee_ici(self.mois, None, Graphie::Accentuee),
            PourquoiDeCote::Ecart { origine, .. } => {
                return format!(
                    "l'écart {} que porte la DSN {} n'est pas compté, {}",
                    socle::texte::de(&origine.libelle(Graphie::Accentuee)),
                    socle::texte::de(&self.mois.libelle(Graphie::Accentuee)),
                    self.manque()
                )
            }
        };
        format!("{} {} n'est pas comptée, {}", quelle, socle::texte::de(&self.mois.libelle(Graphie::Accentuee)), self.manque())
    }

    /// Ce que la lecture dit de plusieurs paies d'un meme salarie, sans le nommer (`non_comptee`, separees).
    pub fn non_comptees(liste: &[PaieDeCote]) -> String {
        liste.iter().map(PaieDeCote::non_comptee).collect::<Vec<_>>().join(" ; ")
    }

    /// Ce que la lecture en dit.
    pub fn phrase(&self) -> String {
        format!("{} : {}.", self.qui, self.non_comptee())
    }
}

/// LES MOIS QUI SE CORRIGENT AILLEURS QUE DANS LEUR DSN, chacun avec le mois dont la DSN portera ses corrections qui
/// attendent : sa DSN est partie et son annule-et-remplace n'est plus admis
/// (`declarations::produire_regularisations::se_corrige_ailleurs`), et la DSN qui les porte est la premiere d'un mois
/// suivant qui n'est pas partie (`compagnie::etat_dsn::dsn_qui_porte`). Le seul a le savoir est au-dessus de
/// l'engagement (l'echeance, l'etat des DSN) : il le construit (`compagnie::etat_dsn::porteurs_des_corrections`) et le
/// passe a ce qui lit ce qui est verse dans un mois (`verses_du_mois`). Un mois dont on ne sait pas dire s'il se corrige
/// ailleurs (son echeance ne se calcule pas, le NIC de la fiche Employeur attend) le dit, avec sa phrase : il ne ferme
/// pas la lecture des autres (« Le logiciel est doux »), ses paies que sa DSN n'a pas declarees se mettent de cote. Il ne
/// sait que les mois jusqu'a `jusqu_a` (`None` : tous), et les corrections qui attendent des seuls porteurs de ces mois
/// (`attentes`, calculees une fois par geste, `corrections_qui_attendent`) : un mois d'apres ne se lit pas avec lui.
#[derive(Debug, Clone)]
pub struct PorteursDesCorrections {
    jusqu_a: Option<Mois>,
    porteurs: BTreeMap<Mois, Mois>,
    inconnus: BTreeMap<Mois, String>,
    /// Les corrections de chaque mois qui attendent d'etre portees, quand son porteur est un mois lu.
    attentes: BTreeMap<Mois, CorrectionsQuiAttendent>,
}

/// LES CORRECTIONS D'UN MOIS QUI ATTENDENT D'ETRE PORTEES PAR LA DSN D'UN MOIS SUIVANT (`corrections_qui_attendent`) :
/// les ecarts qu'elle portera, et ceux qui ne se calculent pas (chacun sur son contrat).
///
/// Corrections d'un mois qui attendent d'être portées par la DSN d'un mois suivant : les écarts, et ceux qui ne se
/// calculent pas (calculées une fois par geste, `corrections_qui_attendent`, relues par les états du mois porteur).
#[derive(Debug, Clone)]
pub struct CorrectionsQuiAttendent {
    ecarts: Vec<EcartDeclare>,
    de_cote: Vec<PaieDeCote>,
}

impl CorrectionsQuiAttendent {
    /// Rien n'attend : ni ecart, ni ecart qui ne se calcule pas.
    fn vide(&self) -> bool {
        self.ecarts.is_empty() && self.de_cote.is_empty()
    }
}

/// Ou se corrige un mois (`PorteursDesCorrections::de`).
///
/// Où se déclare la correction d'un mois : dans sa propre DSN, dans celle d'un mois suivant, ou nulle part tant que ses
/// porteurs ne se lisent pas (la phrase).
pub enum OuSeCorrige<'a> {
    /// Dans sa DSN : elle n'est pas partie, ou son annule-et-remplace est encore admis.
    DansSaDsn,
    /// Dans la DSN de ce mois-la.
    Ailleurs(Mois),
    /// On ne sait pas le dire : la phrase dit ce qui manque.
    NeSeLitPas(&'a str),
}

impl PorteursDesCorrections {
    /// Aucun mois lu jusqu'a `jusqu_a` (`None` : tous) ne se corrige encore ailleurs.
    pub fn jusqu_a(jusqu_a: Option<Mois>) -> PorteursDesCorrections {
        PorteursDesCorrections { jusqu_a, porteurs: BTreeMap::new(), inconnus: BTreeMap::new(), attentes: BTreeMap::new() }
    }

    /// Le dernier mois lu (`None` : tous).
    pub fn dernier_lu(&self) -> Option<Mois> {
        self.jusqu_a
    }

    /// `mois` se corrige dans la DSN de `porteur`, un mois d'apres ceux qui se lisent.
    pub fn porte_plus_loin(&mut self, mois: Mois, porteur: Mois) {
        self.porteurs.insert(mois, porteur);
    }

    /// `mois` se corrige dans la DSN de `porteur`, un mois lu ; `attente` : ce qui attend d'y etre porte.
    pub fn porte(&mut self, mois: Mois, porteur: Mois, attente: CorrectionsQuiAttendent) {
        self.porteurs.insert(mois, porteur);
        self.attentes.insert(mois, attente);
    }

    /// On ne sait pas dire ou `mois` se corrige : `phrase` dit ce qui manque.
    pub fn ne_se_lit_pas(&mut self, mois: Mois, phrase: String) {
        self.inconnus.insert(mois, phrase);
    }

    /// Les mois dont on ne sait pas dire ou ils se corrigent, chacun avec sa phrase (`ne_se_lit_pas`).
    pub fn inconnus(&self) -> impl Iterator<Item = (Mois, &str)> {
        self.inconnus.iter().map(|(m, p)| (*m, p.as_str()))
    }

    /// Ou `mois` se corrige.
    pub fn de(&self, mois: Mois) -> OuSeCorrige<'_> {
        if let Some(p) = self.inconnus.get(&mois) {
            return OuSeCorrige::NeSeLitPas(p);
        }
        match self.porteurs.get(&mois) {
            Some(p) => OuSeCorrige::Ailleurs(*p),
            None => OuSeCorrige::DansSaDsn,
        }
    }

    /// LES MOIS DONT LA DSN PORTE DES ECARTS : ceux dont la DSN a porte une correction d'un mois d'avant (le `par` d'un
    /// depart), et ceux dont la DSN portera une correction qui attend (`porte`, `attentes`). Un porteur a qui rien
    /// n'attend n'en est pas un : il n'a rien a montrer. Chacun a des ecarts a montrer (`verses_du_mois`), meme sans paie a
    /// lui.
    pub fn mois_qui_portent(&self, departs: &Departs) -> std::collections::BTreeSet<Mois> {
        let partis = departs.engagements().flat_map(|(cle, numero)| departs.de(cle, numero).iter()).filter(|d| d.envoi == Envoi::Dsn).filter_map(|d| d.par);
        let attendus = self.attentes.iter().filter(|(_, a)| !a.vide()).filter_map(|(m, _)| self.porteurs.get(m).copied());
        partis.chain(attendus).collect()
    }

    /// Ce que la DSN de `porteur` portera des mois d'avant, dans l'ordre des mois. Un mois dont elle porte les corrections
    /// sans qu'elles aient ete calculees : un defaut (`porte` les garde pour chaque porteur lu).
    fn attentes_de(&self, porteur: Mois) -> R<Vec<&CorrectionsQuiAttendent>> {
        self.porteurs
            .iter()
            .filter(|(m, p)| **p == porteur && **m < porteur)
            .map(|(m, _)| {
                self.attentes.get(m).ok_or_else(|| socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::mots!("les corrections de {} que la DSN de {} porte n'ont pas été calculées", m, porteur)))
            })
            .collect()
    }
}

/// LES CORRECTIONS DE `mois` QUI ATTENDENT D'ETRE PORTEES PAR LA DSN DE `porteur`, la meme question que la DSN se pose
/// et dans le meme ordre (`declarations::produire_regularisations::regularisations_pour`) : la paie annulee de chaque
/// engagement retire que la derniere DSN a declare actif (`NonActif::correction_due`), la paie presente de chaque
/// engagement valide dont la paie n'est plus celle que les DSN d'avant `porteur` ont declaree (`correction_due`), l'etat
/// present de chaque versement de rappels qui a change (`versement_a_corriger`). Ce qui ne se calcule pas se met de cote
/// sur son contrat (`ou_de_cote`). Calculees une fois par geste, par qui construit `PorteursDesCorrections`
/// (`compagnie::etat_dsn::porteurs_des_corrections`), et relues par `ecarts_portes`. Une valeur qui attend d'etre saisie de
/// nouveau met de cote le contrat qui la lit (`Contexte::exiger_lisible`), et lui seul. `seul` : du seul salarie nomme.
pub fn corrections_qui_attendent(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, porteur: Mois, departs: &Departs, seul: Option<&IdSalarie>) -> R<CorrectionsQuiAttendent> {
    let garde = |o: &Objet| Ok(seul.is_none_or(|s| o.carte().salarie.as_ref() == Some(s)));
    let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let (mut ecarts, mut de_cote) = (Vec::new(), Vec::new());
    // Les annulations d'abord, avant que la vue du mois ne se lise : un mois que plus rien ne montre peut encore avoir un
    // engagement retire a annuler (le meme ordre que la DSN).
    let non_actifs = non_actifs_du_mois(ctx, mois)?;
    for a in annulations_dues(ctx, compagnie, mois, &non_actifs, porteur, departs, garde) {
        let a = a?;
        let qui = qui_de(ctx, a.non_actif.objet());
        let lu = a.due.and_then(|due| {
            let Some(declarees) = due else { return Ok(None) };
            let Some(avant) = declarees.last().map(|d| d.paie.clone()) else { return Ok(None) };
            let apres = avant.annulee();
            EcartDeclare::entre(ctx, &qui, mois, porteur, avant, apres, taux_de_pas_initial(&declarees)).map(Some)
        });
        if let Some(Some(e)) = ou_de_cote(lu, &mut de_cote, |phrase| Ok(de_cote_d_un_ecart(porteur, qui.clone(), mois, Some(a.non_actif.objet()), phrase)))? {
            ecarts.push(e);
        }
    }
    if let Some(data) = stock.vue_du_mois(mois)? {
        for c in corrections_dues(ctx, compagnie, mois, Some(porteur), departs, garde)? {
            let c = c?;
            let qui = qui_de(ctx, &c.valide.objet);
            let lu = c.due.and_then(|due| {
                let Some(declarees) = due else { return Ok(None) };
                let apres = c.valide.paie(ctx, compagnie, &data, c.rang)?;
                let avant = match declarees.last() {
                    Some(d) => d.paie.clone(),
                    None => apres.annulee(),
                };
                EcartDeclare::entre(ctx, &qui, mois, porteur, avant, apres, taux_de_pas_initial(&declarees)).map(Some)
            });
            if let Some(Some(e)) = ou_de_cote(lu, &mut de_cote, |phrase| Ok(de_cote_d_un_ecart(porteur, qui.clone(), mois, Some(&c.valide.objet), phrase)))? {
                ecarts.push(e);
            }
        }
    }
    for (salarie, numero, v) in compagnie.versements_du_mois(mois)?.into_iter().filter(|(s, _, _)| seul.is_none_or(|x| x == s)) {
        let objet = stock.du_contrat(&salarie, &numero)?;
        let qui = match &objet {
            Some(o) => qui_de(ctx, o),
            None => format!("{} (contrat n° {})", ctx.nomme(&salarie), numero),
        };
        let lu = (|| -> R<Option<EcartDeclare>> {
            let Some(c) = versement_a_corriger(ctx, compagnie, &salarie, &numero, &v, mois, porteur, departs)? else { return Ok(None) };
            let (avant, taux) = match c.declare {
                Some(a) => {
                    let taux = a.pas.as_ref().map(|p| p.taux);
                    (a, taux)
                }
                None => (c.present.annulee(), None),
            };
            EcartDeclare::entre(ctx, &qui, mois, porteur, avant, c.present, taux).map(Some)
        })();
        if let Some(Some(e)) = ou_de_cote(lu, &mut de_cote, |phrase| Ok(de_cote_d_un_ecart(porteur, qui.clone(), mois, objet.as_ref(), phrase)))? {
            ecarts.push(e);
        }
    }
    Ok(CorrectionsQuiAttendent { ecarts, de_cote })
}

/// UN ENGAGEMENT VALIDE D'UN MOIS QUI SE CORRIGE AILLEURS, ET SA CORRECTION DUE (`corrections_dues`) : `due` dit ce qui a
/// ete declare pour lui quand sa paie presente n'est plus celle que les DSN ont declaree (vide : rien ne l'a ete),
/// `None` quand rien n'est du, ou le refus qui empeche de le dire.
///
/// Engagement validé d'un mois et sa correction : due (les paies déclarées qu'elle corrige), ou rien, ou le refus qui
/// empêche de le dire ; choisie à un seul endroit, `corrections_dues` (calculée à la lecture, pour les engagements que
/// le lecteur garde : un établissement), que lisent la DSN qui la porte
/// (`declarations::produire_regularisations::regularisations_pour`), la route `regularisation`, l'état de la DSN du
/// mois (`routes::etapes`) et les corrections qui attendent.
pub struct CorrectionLue {
    pub valide: Valide,
    pub rang: RangDansLeMois,
    pub due: R<Option<Vec<Declaree>>>,
}

/// LES CORRECTIONS DUES DE `mois` DANS LA DSN DE `porteur` (`None` : toutes les DSN parties), LA SEULE SELECTION, que
/// lisent la DSN (`declarations::produire_regularisations::regularisations_pour`), l'ecran des corrections
/// (`routes::regularisation`) et les etats (`corrections_qui_attendent`) : chaque engagement valide du mois, et si sa
/// paie presente n'est plus celle que les DSN anterieures a `porteur` ont declaree, ou qu'aucune n'a declare
/// (`correction_due`). Corriger, c'est modifier l'engagement et le revalider : un engagement en saisie n'est pas encore
/// une correction (ce qui n'est pas valide n'est pas paye). Ce qui ne se lit pas reste sur son engagement : chacun dit
/// qu'en faire. `garde` dit les engagements dont le lecteur parle (un etablissement) : la correction des autres ne se
/// calcule pas ; et chaque correction se calcule quand on la lit (qui cherche la premiere s'arrete a elle).
pub fn corrections_dues<'a>(
    ctx: &'a Contexte,
    compagnie: &'a VariablesDeLaCompagnie,
    mois: Mois,
    porteur: Option<Mois>,
    departs: &'a Departs,
    mut garde: impl FnMut(&Objet) -> R<bool> + 'a,
) -> R<impl Iterator<Item = R<CorrectionLue>> + 'a> {
    let etats = tels_qu_ecrits(ctx, mois, departs)?;
    Ok(RangDansLeMois::de_chacun(etats).filter_map(move |(rang, e)| {
        let valide = e.valide()?.clone();
        match garde(&valide.objet) {
            Err(x) => Some(Err(x)),
            Ok(false) => None,
            Ok(true) => {
                let due = correction_due(ctx, compagnie, &valide, departs, mois, porteur);
                Some(Ok(CorrectionLue { valide, rang, due }))
            }
        }
    }))
}

/// COMBIEN DE CORRECTIONS SONT DUES (`corrections_dues`) : la decision seule (`correction_est_due`), sans rien calculer ; une
/// valeur a saisir de nouveau n'empeche pas de les compter.
pub fn nombre_de_corrections(ctx: &Contexte, mois: Mois, porteur: Option<Mois>, departs: &Departs, garde: impl Fn(&Objet) -> R<bool>) -> R<usize> {
    let mut n = 0;
    for e in tels_qu_ecrits(ctx, mois, departs)? {
        let Some(v) = e.valide() else { continue };
        if garde(&v.objet)? && correction_est_due(ctx, v, departs, mois, porteur)? {
            n += 1;
        }
    }
    Ok(n)
}

/// COMBIEN D'ANNULATIONS SONT DUES (`annulations_dues`), sans rien calculer, comme `nombre_de_corrections`.
pub fn nombre_d_annulations(ctx: &Contexte, mois: Mois, non_actifs: &[NonActif], porteur: Mois, departs: &Departs, garde: impl Fn(&Objet) -> R<bool>) -> R<usize> {
    let mut n = 0;
    for x in non_actifs {
        if garde(x.objet())? && x.correction_est_due(ctx, departs, mois, porteur)? {
            n += 1;
        }
    }
    Ok(n)
}

/// Tous les engagements, pour `corrections_dues` et `annulations_dues` : le lecteur parle du mois entier.
pub fn tout_le_mois(_: &Objet) -> R<bool> {
    Ok(true)
}

/// UN ENGAGEMENT RETIRE D'UN MOIS QUI SE CORRIGE AILLEURS, ET SON ANNULATION DUE (`annulations_dues`) : `due` dit ce qui
/// a ete declare pour lui quand la derniere DSN de ce mois l'a declare actif, `None` quand rien n'est du, ou le refus qui
/// empeche de le dire.
///
/// Engagement retiré d'un mois déclaré et son annulation : due, ou rien, ou le refus qui empêche de le dire ; choisie à
/// un seul endroit, `annulations_dues`, avec les mêmes lecteurs.
pub struct AnnulationLue<'n> {
    pub non_actif: &'n NonActif,
    pub due: R<Option<Vec<Declaree>>>,
}

/// LES ANNULATIONS DUES DE `mois` DANS LA DSN DE `porteur`, LA SEULE SELECTION (memes lecteurs que `corrections_dues`) :
/// chaque engagement retire du mois (`non_actifs`, ceux de `non_actifs_du_mois`, que le lecteur lit une fois et garde),
/// et si la derniere DSN qui a declare ce mois l'a declare actif (`NonActif::correction_due`) : ce qui a ete declare pour
/// lui s'annule en entier, et rien ne le remplace. `garde` et le calcul a la lecture : comme `corrections_dues`.
pub fn annulations_dues<'a>(
    ctx: &'a Contexte,
    compagnie: &'a VariablesDeLaCompagnie,
    mois: Mois,
    non_actifs: &'a [NonActif],
    porteur: Mois,
    departs: &'a Departs,
    mut garde: impl FnMut(&Objet) -> R<bool> + 'a,
) -> impl Iterator<Item = R<AnnulationLue<'a>>> + 'a {
    non_actifs.iter().filter_map(move |non_actif| match garde(non_actif.objet()) {
        Err(x) => Some(Err(x)),
        Ok(false) => None,
        Ok(true) => {
            let due = non_actif.correction_due(ctx, compagnie, departs, mois, porteur);
            Some(Ok(AnnulationLue { non_actif, due }))
        }
    })
}

/// UN ECART DE `mois` QUE LA DSN DE `porteur` PORTE ET QUI NE SE LIT PAS, mis de cote sur son contrat (`objet`, quand il
/// est encore parmi les engagements) avec la phrase de son refus.
fn de_cote_d_un_ecart(porteur: Mois, qui: String, mois: Mois, objet: Option<&Objet>, phrase: String) -> PaieDeCote {
    PaieDeCote {
        mois: porteur,
        salarie: objet.and_then(|o| o.carte().salarie.clone()),
        spectacle: objet.and_then(|o| o.carte().spectacle.clone()),
        etablissement: objet.and_then(|o| o.carte().etablissement.clone()),
        numero: objet.and_then(|o| o.carte().numero.clone()),
        dates: None,
        qui,
        pourquoi: PourquoiDeCote::Ecart { origine: mois, phrase },
    }
}

/// CE QUI EST VERSE ET DECLARE DANS UN MOIS, CE QUE LISENT TOUS LES ETATS (le livre, la masse salariale, les virements,
/// le prelevement a la source, le journal comptable, les cotisations par organisme...) : `verses_du_mois`. Ses paies
/// (`paies`), puis celles qu'il ne compte pas (`de_cote`, chacune sa phrase).
///
/// Ce qu'un mois a versé et déclaré, que lit chaque état : virements, journal, masse salariale, PAS, livre,
/// récapitulatif, coût par spectacle) : les paies telles que la DSN du mois les a déclarées, ou la paie validée si elle
/// n'est pas partie, plus les écarts que cette DSN porte des mois d'avant, et les paies mises de côté ; une seule
/// fonction, `etats::verses_du_mois`.
#[derive(Debug, Clone)]
pub struct VersesDuMois {
    pub paies: Vec<PaieDuMois>,
    pub de_cote: Vec<PaieDeCote>,
}

/// UN ECART PORTE PAR LA DSN D'UN MOIS (`porteur`) pour un contrat d'un mois d'avant (`mois_origine`) : la difference
/// entre la paie que cette DSN declare (`apres`) et la precedente declaree (`avant`). Un engagement retire apres sa DSN
/// declare la paie d'avant annulee (`Paie::annulee`) ; un contrat ajoute apres elle a pour paie d'avant la sienne annulee.
/// Ce que la DSN qui le porte en declare se verse avec son mois (BOFiP, BOI-IR-PAS-30-10-50, § 1,
/// `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-extrait-regularisation.md` : un rappel est « porte dans la
/// declaration souscrite au titre du mois au cours duquel est intervenu le versement ») : chaque etat le compte dans ce
/// mois-la, et le mois d'origine reste tel qu'il a ete declare et paye. Son net et son prelevement : l'ecart de net
/// (`EcartDeNet`, le meme calcul que le bulletin rectificatif) ; un trop-verse sans taux d'origine ne se compte pas
/// (`EcartDeclare::entre` refuse, la lecture le met de cote avec la phrase de la DSN).
#[derive(Debug, Clone)]
pub struct EcartDeclare {
    pub mois_origine: Mois,
    pub porteur: Mois,
    pub avant: Paie,
    pub apres: Paie,
    pas: droit::pas::Versement,
    a_verser: Montant,
    remuneration: Vec<crate::calcul::LigneBrut>,
    lignes: Vec<crate::calcul::LigneCotisation>,
    bases: BTreeMap<droit::assiette::Assiette, crate::calcul::BaseDeCotisation>,
}

impl EcartDeclare {
    /// L'ecart entre `avant` et `apres` (la paie de `mois_origine` que la DSN de `porteur` declare pour `qui`), son
    /// prelevement au taux initialement utilise pour un trop-verse (`taux_initial`, `taux_de_pas_initial`). Refus : un
    /// trop-verse sans taux d'origine (`phrase_sans_taux_d_origine`).
    fn entre(ctx: &Contexte, qui: &str, mois_origine: Mois, porteur: Mois, avant: Paie, apres: Paie, taux_initial: Option<droit::pas::TauxDePas>) -> R<EcartDeclare> {
        let net = EcartDeNet::entre(ctx, &avant, &apres, taux_initial, porteur)?;
        let (Some(a_verser), Some(pas)) = (net.a_verser(), net.pas) else {
            return Err(refus(phrase_sans_taux_d_origine(mois_origine, qui)));
        };
        let toutes = |p: &Paie| p.lignes.iter().cloned().chain(p.rappels.iter().flat_map(|r| r.lignes.iter().cloned())).collect::<Vec<_>>();
        let lignes = crate::rappel::lignes_en_difference(&toutes(&apres), &toutes(&avant))?;
        let remunerations = |p: &Paie| p.remuneration.iter().cloned().chain(p.rappels.iter().flat_map(|r| r.remuneration.iter().cloned())).collect::<Vec<_>>();
        let mut remuneration = remunerations(&apres);
        remuneration.extend(remunerations(&avant).into_iter().map(|l| crate::calcul::LigneBrut {
            montant: Montant::ZERO - l.montant,
            heures_annexes: socle::grandeurs::Heures::ZERO - l.heures_annexes,
            heures_faites: l.heures_faites.map(|h| socle::grandeurs::Heures::ZERO - h),
            ..l
        }));
        let mut bases = BTreeMap::new();
        for a in apres.bases.keys().chain(avant.bases.keys()) {
            // Une assiette qu'une seule des deux paies porte compte entiere, de son signe.
            let difference = match (apres.bases.get(a), avant.bases.get(a)) {
                (Some(x), Some(y)) => x.moins(*y)?,
                (Some(x), None) => *x,
                (None, Some(y)) => crate::calcul::BaseDeCotisation::nulle(*a).moins(*y)?,
                (None, None) => continue,
            };
            bases.insert(*a, difference);
        }
        Ok(EcartDeclare { mois_origine, porteur, avant, apres, pas, a_verser, remuneration, lignes, bases })
    }

    /// Le prelevement de l'ecart, tel que la DSN qui le porte le declare (`EcartDeNet::pas`).
    pub fn pas(&self) -> &droit::pas::Versement {
        &self.pas
    }

    /// CE QUE L'ECART VERSE AU SALARIE (`EcartDeNet::a_verser`, le meme que le bulletin rectificatif) ; negatif : un
    /// trop-verse, a recuperer sur le salarie.
    pub fn a_verser(&self) -> Montant {
        self.a_verser
    }

    /// Un trop-verse : le salarie a recu plus que ce que la DSN declare (`a_verser` negatif). Ce qu'il doit se montre « à
    /// récupérer sur le salarié » : ni un virement, ni un net.
    pub fn indu(&self) -> bool {
        self.a_verser < Montant::ZERO
    }

    /// Ce que l'ecart dit de son mois d'origine, dans une phrase : « écart de septembre 2026 ».
    pub fn dit(&self) -> String {
        format!("écart {}", socle::texte::de(&self.mois_origine.libelle(Graphie::Accentuee)))
    }
}

/// CE QUI NE SE LIT PAS SE MET DE COTE (« Le logiciel est doux ») : `r` lu, ou mis de cote sur la chose qu'il concerne
/// (`poser`, avec la phrase du refus) quand le refus dit un manque (`Echec::dit_un_manque`) ; une panne remonte avec sa
/// classe, elle ne se deguise pas en manque.
fn ou_de_cote<T>(r: R<T>, de_cote: &mut Vec<PaieDeCote>, poser: impl FnOnce(String) -> R<PaieDeCote>) -> R<Option<T>> {
    match r {
        Ok(x) => Ok(Some(x)),
        Err(e) if !e.dit_un_manque() => Err(e),
        Err(e) => {
            de_cote.push(poser(e.phrase)?);
            Ok(None)
        }
    }
}

/// L'ETAT D'UN VERSEMENT DE RAPPELS QU'UN DEPART A EMPORTE : le dernier etat valide (ce que les DSN en ont declare,
/// puis le present, `rappel::Versement::declares`, `valide`) valide au plus tard quand il est parti
/// (`rappel::Versement::declare_par`, le meme moment). `None` : aucun ne l'etait.
fn etat_emporte<'v>(v: &'v crate::rappel::Versement, d: &Depart) -> Option<&'v crate::rappel::VersementDeRappels> {
    v.declares.iter().chain(v.valide.iter()).filter(|s| InstantOuJour::from(s.le) <= d.le).last()
}

/// L'ECART D'UN VERSEMENT DE RAPPELS de `mois` (contrat fini `numero` de `salarie`) que la DSN de `porteur` a deja porte :
/// l'etat que son dernier depart par elle a emporte (`etat_emporte`), compare a celui que le depart d'avant avait
/// emporte (rien : l'etat d'apres, annule). Le meme ecart que la DSN a declare
/// (`declarations::produire_regularisations::versements_a_corriger` : ce qui a ete declare s'annule, l'etat present le
/// remplace).
fn ecart_d_un_versement_porte(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, v: &crate::rappel::Versement, mois: Mois, porteur: Mois, departs: &Departs,
) -> R<EcartDeclare> {
    let siens: Vec<&Depart> = departs.de(salarie, numero).iter().filter(|d| d.envoi == Envoi::Dsn && d.mois == Some(mois)).collect();
    // L'appel ne se fait que pour un contrat qu'un depart par `porteur` porte (`ecarts_portes`) : sans lui, un defaut.
    let defaut = || socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::mots!("{} : aucune DSN de {} n'a porté le versement de rappels de {}", ctx.nomme(salarie), porteur, mois));
    let premier = siens.iter().position(|d| d.par == Some(porteur)).ok_or_else(defaut)?;
    let dernier = siens.iter().rposition(|d| d.par == Some(porteur)).ok_or_else(defaut)?;
    let illisible = || socle::refus!("{} : ce que la DSN a déclaré du versement des rappels de salaire {} ne se relit pas dans son entrée.", ctx.nomme(salarie), socle::texte::de(&mois.libelle(Graphie::Accentuee)));
    let apres_etat = etat_emporte(v, siens[dernier]).ok_or_else(illisible)?;
    let avant_etat = match premier.checked_sub(1) {
        Some(i) => Some(etat_emporte(v, siens[i]).ok_or_else(illisible)?),
        None => None,
    };
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let base = derniere_paie(ctx, compagnie, &o, mois)?;
    let apres = apres_etat.en_paie(&base, mois);
    let (avant, taux) = match avant_etat {
        Some(s) => (s.en_paie(&base, mois), Some(s.pas.taux)),
        None => (apres.annulee(), None),
    };
    EcartDeclare::entre(ctx, &qui_de(ctx, &o), mois, porteur, avant, apres, taux)
}

/// LES ECARTS QUE LA DSN DE `porteur` PORTE, de chaque mois d'avant, et ce qui ne s'en lit pas (`de_cote`, chacun sur
/// son contrat) : ceux qu'elle a declares, quand elle est partie (chaque contrat qu'un depart par elle porte, `par ==
/// porteur` : la paie qu'elle declare comparee a la precedente declaree, `paies_declarees`, que l'engagement soit
/// valide, remis en saisie ou retire depuis ; l'etat d'un versement de rappels qu'elle a emporte, `ecart_d_un_versement_porte`) ;
/// et, tant qu'elle n'est pas partie, les corrections qui attendent des mois dont elle les portera, telles que
/// `PorteursDesCorrections` les a calculees une fois pour le geste (`corrections_qui_attendent`). `seul` : du seul salarie
/// nomme, comme `porteurs`.
pub(crate) fn ecarts_portes(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, porteur: Mois, departs: &Departs, porteurs: &PorteursDesCorrections, seul: Option<&IdSalarie>, de_cote: &mut Vec<PaieDeCote>,
) -> R<Vec<EcartDeclare>> {
    let mut out = Vec::new();
    let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // Ce qu'elle a deja declare : les contrats qu'un depart par elle porte, et rien d'autre.
    let mut portes: Vec<(Mois, IdSalarie, crate::numeros::NumeroContrat)> = Vec::new();
    for (cle, numero) in departs.engagements().filter(|(cle, _)| seul.is_none_or(|s| s == *cle)) {
        for d in departs.de(cle, numero).iter().filter(|d| d.envoi == Envoi::Dsn && d.par == Some(porteur)) {
            // Un depart de DSN dit toujours son mois (`Depart::mois`) : sans lui, un defaut.
            let mois = d.mois.ok_or_else(|| socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::mots!("{} : un départ de DSN porté par {} ne dit pas son mois", ctx.nomme(cle), porteur)))?;
            let porte = (mois, cle.clone(), numero.clone());
            if !portes.contains(&porte) {
                portes.push(porte);
            }
        }
    }
    portes.sort_by_key(|(m, _, _)| *m);
    for (mois, cle, numero) in portes {
        let versement = compagnie.versements_du_mois(mois)?.into_iter().find(|(s, n, _)| *s == cle && *n == numero).map(|(_, _, v)| v);
        let objet = stock.du_contrat(&cle, &numero)?;
        let qui = match &objet {
            Some(o) => qui_de(ctx, o),
            None => format!("{} (contrat n° {})", ctx.nomme(&cle), numero),
        };
        let lus: R<Vec<EcartDeclare>> = match (&versement, &objet) {
            (Some(v), _) => ecart_d_un_versement_porte(ctx, compagnie, &cle, &numero, v, mois, porteur, departs).map(|e| vec![e]),
            (None, Some(o)) => (|| {
                let declarees = paies_declarees(ctx, compagnie, o, departs, mois, None)?;
                let taux = taux_de_pas_initial(&declarees);
                let mut ecarts = Vec::new();
                for (i, d) in declarees.iter().enumerate().filter(|(_, d)| d.par == Some(porteur)) {
                    let avant = match i.checked_sub(1) {
                        Some(j) => declarees[j].paie.clone(),
                        None => d.paie.annulee(),
                    };
                    ecarts.push(EcartDeclare::entre(ctx, &qui, mois, porteur, avant, d.paie.clone(), taux)?);
                }
                Ok(ecarts)
            })(),
            (None, None) => Err(socle::refus!("{} : le contrat que la DSN {} a corrigé n'est plus parmi les engagements.", qui, socle::texte::de(&porteur.libelle(Graphie::Accentuee)))),
        };
        if let Some(ecarts) = ou_de_cote(lus, de_cote, |phrase| Ok(de_cote_d_un_ecart(porteur, qui.clone(), mois, objet.as_ref(), phrase)))? {
            out.extend(ecarts);
        }
    }
    // Ce qu'elle portera, tant qu'elle n'est pas partie : calcule une fois pour le geste, relu ici.
    for attente in porteurs.attentes_de(porteur)? {
        out.extend(attente.ecarts.iter().cloned());
        de_cote.extend(attente.de_cote.iter().cloned());
    }
    Ok(out)
}

/// CE QUI EST VERSE ET DECLARE DANS `mois` (`VersesDuMois`), LE SEUL CHEMIN DES ETATS : pour chaque engagement du mois,
/// valide, remis en saisie ou retire depuis, la paie que la DSN de ce mois elle-meme a declaree (`sa_declaration`, la
/// regle 4 : ce qui est declare se lit ; son prelevement est celui que le bulletin a retenu) ; celle qu'aucune DSN n'a
/// declaree, sa paie ecrite (`validees_lues`), sauf quand le mois se corrige ailleurs (`PorteursDesCorrections`) : elle
/// se declare alors dans la DSN d'un mois suivant, qui la porte en ecart ; puis chaque engagement importe paye ce mois
/// (`importe::Importe::paie` : ce que les pieces de l'ancien logiciel en disent, dans les mots du moteur), les
/// versements de rappels des contrats finis tels que la DSN du mois les a emportes (`versements_verses`), et chaque ecart
/// que la DSN de ce mois porte d'un mois d'avant (`ecarts_portes`, `PaieDuMois::Ecart`). Un engagement en saisie
/// qu'aucune DSN n'a declare n'est pas paye. Ce qui part (DSN, documents) ne lit que la saisie (`validees_du_mois`) : un
/// mois importe a deja ete declare. Une paie qui ne se compte pas (`PaieDeCote` : une paie reprise dont la nature reste a
/// dire ou que le meme contrat paie aussi ici, une paie validee qui ne se calcule pas faute d'une case, ce qu'une DSN a
/// declare et qui ne se relit pas, un ecart qui ne se calcule pas) n'y est pas : elle se rend a part, et l'etat qui lit
/// le mois la dit sans refuser le reste ; seuls le disque et un defaut du logiciel remontent.
pub fn verses_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, porteurs: &PorteursDesCorrections) -> R<VersesDuMois> {
    // Les porteurs ne savent que les mois jusqu'au dernier lu : un mois d'apres, un defaut de l'appelant.
    if let Some(dernier) = porteurs.dernier_lu().filter(|d| mois > *d) {
        return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::mots!("{} se lit avec des corrections lues jusqu'à {} seulement", mois, dernier)));
    }
    let ou = porteurs.de(mois);
    let mut de_cote_ici: Vec<PaieDeCote> = Vec::new();
    // Les paies que la DSN de ce mois a declarees sur une autre version que la presente, et les engagements dont la paie
    // ecrite ne se compte pas ici (sa fiche et son numero de contrat).
    let mut declarees: Vec<Paie> = Vec::new();
    let mut pas_ici: Vec<(Option<IdSalarie>, Option<crate::numeros::NumeroContrat>)> = Vec::new();
    // Un engagement remis en saisie apres que la DSN l'a declare reste paye tel que declare.
    for e in tels_qu_ecrits(ctx, mois, departs)? {
        let o = e.objet();
        let cle = (o.carte().salarie.clone(), o.carte().numero.clone());
        let presente = e.valide().and_then(Valide::version);
        let lue = ou_de_cote(sa_declaration(ctx, compagnie, o, departs, mois, presente), &mut de_cote_ici, |phrase| PaieDeCote::de_l_objet(ctx, o, mois, PourquoiDeCote::NonLue(phrase)))?;
        match (lue, e.valide().is_some(), &ou) {
            // Mise de cote : sa paie ecrite ne se compte pas non plus.
            (None, _, _) => pas_ici.push(cle),
            // Declaree telle qu'elle est ecrite : la paie ecrite se lit (`validees_lues`).
            (Some(SaDeclaration::Presente), _, _) => {}
            (Some(SaDeclaration::Declaree(p)), _, _) => {
                pas_ici.push(cle);
                declarees.push(p);
            }
            // Declaree d'abord par la DSN d'un mois suivant : elle y est un ecart (`ecarts_portes`).
            (Some(SaDeclaration::DAbordAilleurs), _, _) => pas_ici.push(cle),
            // En saisie, aucune DSN ne l'a declaree : elle n'est pas payee.
            (Some(SaDeclaration::Aucune), false, _) => {}
            (Some(SaDeclaration::Aucune), true, OuSeCorrige::DansSaDsn) => {}
            // Le mois se corrige ailleurs : la DSN qui le porte la declare, en ecart.
            (Some(SaDeclaration::Aucune), true, OuSeCorrige::Ailleurs(_)) => pas_ici.push(cle),
            (Some(SaDeclaration::Aucune), true, OuSeCorrige::NeSeLitPas(phrase)) => {
                pas_ici.push(cle);
                de_cote_ici.push(PaieDeCote::de_l_objet(ctx, o, mois, PourquoiDeCote::NonLue(phrase.to_string()))?);
            }
        }
    }
    // Un engagement retire apres que la DSN du mois l'a declare reste paye dans ce mois, tel que declare ; son retrait
    // est un ecart que la DSN d'un mois suivant porte.
    for n in non_actifs_du_mois(ctx, mois)? {
        let o = n.objet();
        let lue = ou_de_cote(sa_declaration(ctx, compagnie, o, departs, mois, None), &mut de_cote_ici, |phrase| PaieDeCote::de_l_objet(ctx, o, mois, PourquoiDeCote::NonLue(phrase)))?;
        if let Some(SaDeclaration::Declaree(p)) = lue {
            declarees.push(p);
        }
    }
    let garder = |v: &Valide| !pas_ici.contains(&(v.objet.carte().salarie.clone(), v.objet.carte().numero.clone()));
    let mut ici = match validees_lues(ctx, compagnie, mois, departs, &garder, Lire::CeQuiSeLit)? {
        Some((_, p, d)) => (p, d),
        None => (Vec::new(), Vec::new()),
    };
    ici.0.extend(declarees);
    ici.0.retain(|p| !p.sans_paie());
    ici.1.extend(de_cote_ici);
    // REGARDER N'EST JAMAIS REFUSE (« Le logiciel est doux ») : un contrat repris dont la nature reste a dire ne ferme pas
    // la lecture des autres ; il se met de cote et dit ce qui lui manque. Les autres se rangent (`Importe::paie`).
    let (validees, reprises, mut de_cote) = paies_du_mois_de(ctx, mois, None, ici, &|i, p| match i.a_dire() {
        true => Ok(Err(i.mise_de_cote(ctx, mois, p, PourquoiDeCote::NatureADire { chiffres: p.chiffres()? })?)),
        false => Ok(Ok(i.paie(ctx, mois)?)),
    })?;
    let mut paies: Vec<PaieDuMois> = validees.into_iter().map(PaieDuMois::Validee).collect();
    // Les versements de rappels des contrats finis : des paies de ce mois qui ne versent que des rappels.
    paies.extend(versements_verses(ctx, compagnie, mois, departs, &ou, &mut de_cote)?.into_iter().map(PaieDuMois::Validee));
    paies.extend(reprises.into_iter().map(PaieDuMois::Importee));
    paies.extend(ecarts_portes(ctx, compagnie, mois, departs, porteurs, None, &mut de_cote)?.into_iter().map(|e| PaieDuMois::Ecart(Box::new(e))));
    Ok(VersesDuMois { paies, de_cote })
}

/// CE QUE LA DSN DE `mois` A DECLARE POUR L'ENGAGEMENT `o` (`sa_declaration`).
enum SaDeclaration {
    /// Sa version presente (`presente`) : la paie ecrite est celle qu'elle a declaree.
    Presente,
    /// Une autre version : la paie que cette version a ecrite (regle 4 : ce qui est declare se lit).
    Declaree(Paie),
    /// Pas elle : la DSN d'un mois suivant l'a declaree la premiere, en correction.
    DAbordAilleurs,
    /// Aucune DSN n'a declare ce mois pour lui.
    Aucune,
}

/// CE QUE LA DSN DE `mois` ELLE-MEME A DECLARE pour l'engagement `o` (le dernier depart de sa DSN, `par` vide : un
/// annule-et-remplace remplace le precedent), sans relire les corrections qu'une DSN suivante a portees : c'est ce que le
/// mois a paye (`verses_du_mois`). `presente` : la version presente de l'engagement valide, dont la paie ecrite se lit
/// telle quelle. Une version declaree sans paie de ce mois est un defaut du logiciel : une DSN ne part que d'une paie
/// ecrite.
fn sa_declaration(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, departs: &Departs, mois: Mois, presente: Option<VersionDeLEngagement>) -> R<SaDeclaration> {
    let siens = ses_departs(o, departs);
    let Some(d) = depart_de_sa_dsn(siens, mois) else {
        let ailleurs = siens.iter().any(|d| d.envoi == Envoi::Dsn && d.mois == Some(mois));
        return Ok(if ailleurs { SaDeclaration::DAbordAilleurs } else { SaDeclaration::Aucune });
    };
    if Some(d.version) == presente {
        return Ok(SaDeclaration::Presente);
    }
    // La version declaree peut manquer a l'engagement tel qu'il est ecrit (`version_ecrite`), ou ne pas avoir de paie de
    // ce mois : ce qui a ete declare ne se relit pas, et la paie se met de cote sur son contrat (`ou_de_cote`).
    paie_de_la_version_n(ctx, compagnie, o, d.version, mois)?
        .map(SaDeclaration::Declaree)
        .ok_or_else(|| socle::refus!("{} : la version {} sur laquelle la DSN {} est partie n'a pas de paie de ce mois", qui_de(ctx, o), d.version, socle::texte::de(&mois.libelle(Graphie::Accentuee))))
}

/// LE DEPART DE LA DSN DE `mois` ELLE-MEME parmi les departs `siens` d'un contrat : le dernier (un annule-et-remplace
/// remplace le precedent), `par` vide (une DSN suivante qui porte une correction n'est pas la DSN du mois). Le seul
/// endroit qui le dit : `sa_declaration`, `paie_de_sa_dsn`, `versements_verses`.
fn depart_de_sa_dsn(siens: &[Depart], mois: Mois) -> Option<&Depart> {
    siens.iter().filter(|d| d.envoi == Envoi::Dsn && d.mois == Some(mois) && d.par.is_none()).last()
}

/// LA PAIE QUE LA DSN DE `mois` ELLE-MEME A DECLAREE pour l'engagement `o` (`sa_declaration`), telle que sa version l'a
/// ecrite ; `None` : aucune DSN de ce mois ne l'a declare. Ce qu'un bulletin du mois a retenu d'impot se lit la (CGI art.
/// 1671 : `documents::prelevement`).
pub fn paie_de_sa_dsn(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, departs: &Departs, mois: Mois) -> R<Option<Paie>> {
    match depart_de_sa_dsn(ses_departs(o, departs), mois) {
        Some(d) => paie_de_la_version_n(ctx, compagnie, o, d.version, mois),
        None => Ok(None),
    }
}

/// LES VERSEMENTS DE RAPPELS DES CONTRATS FINIS QUE `mois` VERSE, en paies de ce mois (`rappel::VersementDeRappels::en_paie`),
/// et ce qui ne s'en lit pas (`de_cote`) : l'etat que la DSN du mois a emporte, quand elle est partie (`etat_emporte`,
/// regle 4) ; sinon l'etat valide present, sauf quand le mois se corrige ailleurs (`ou`) : la DSN qui le porte le declare
/// alors, en ecart (`ecarts_portes`). Un versement en saisie n'y est pas : ce qui n'est pas valide n'est pas paye.
fn versements_verses(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, ou: &OuSeCorrige, de_cote: &mut Vec<PaieDeCote>) -> R<Vec<Paie>> {
    let mut out = Vec::new();
    for (salarie, numero, v) in compagnie.versements_du_mois(mois)? {
        let lu = (|| -> R<Option<Paie>> {
            let sa_dsn = depart_de_sa_dsn(departs.de(&salarie, &numero), mois);
            let etat = match (sa_dsn, ou) {
                (Some(d), _) => Some(etat_emporte(&v, d).ok_or_else(|| {
                    socle::refus!("{} : ce que la DSN {} a déclaré du versement des rappels de salaire ne se relit pas dans son entrée.", ctx.nomme(&salarie), socle::texte::de(&mois.libelle(Graphie::Accentuee)))
                })?),
                (None, OuSeCorrige::DansSaDsn) => v.valide.as_ref(),
                (None, OuSeCorrige::Ailleurs(_)) => None,
                (None, OuSeCorrige::NeSeLitPas(phrase)) => return Err(refus(phrase.to_string())),
            };
            let Some(etat) = etat else { return Ok(None) };
            let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&salarie, &numero), &salarie, &numero, mois)?;
            Ok(Some(etat.en_paie(&derniere_paie(ctx, compagnie, &o, mois)?, mois)))
        })();
        let poser = |phrase: String| -> R<PaieDeCote> {
            Ok(PaieDeCote {
                mois,
                salarie: Some(salarie.clone()),
                spectacle: None,
                etablissement: None,
                numero: Some(numero.clone()),
                dates: None,
                qui: format!("{} (contrat n° {})", ctx.nomme(&salarie), numero),
                pourquoi: PourquoiDeCote::NonLue(phrase),
            })
        };
        if let Some(Some(p)) = ou_de_cote(lu, de_cote, poser)? {
            out.push(p);
        }
    }
    Ok(out)
}

/// LES PAIES DE `mois` D'ICI ET DE L'ANCIEN LOGICIEL, LE SEUL ENDROIT QUI LES ASSEMBLE : `ici`, les paies validees que
/// le lecteur a lues (ecrites pour un etat, `verses_du_mois` ; declarees pour une DSN, `dsn::paies_de_l_annee`) avec
/// celles qu'il a mises de cote, puis les paies reprises du mois (`importe::du_mois`), chacune lue par `lire`. Ce que lisent les etats et
/// les montants de l'annee d'un etablissement (la DSN de decembre, le solde de la taxe d'apprentissage, la contribution
/// supplementaire a l'apprentissage).
///
/// - `ici` : TOUTES les paies d'ici du mois, de tous les etablissements : la garde du doublon les lit toutes.
/// - CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS : une paie reprise qu'une paie d'ici du mois, comptee ou mise de cote
///   faute d'une case, paie aussi (`IdentiteDePaie::payee_par`, la regle de l'import) se met de cote (`PourquoiDeCote::PayeeDeuxFois`),
///   comme `LuDUnMois::versees` ne la lit pas. La paie d'ici fait foi : la reprise mise de cote est rattachee a
///   l'etablissement de la paie d'ici. La garde se fait sur toutes les
///   paies du mois, AVANT l'etablissement : une reprise est de l'etablissement que sa DSN declare
///   (`PaieVersee::etablissement`), la paie d'ici peut etre d'un autre.
/// - `nic` : puis seulement l'etablissement `nic` (son rattachement, la fiche Employeur du mois), AVANT tout refus :
///   une paie d'un autre etablissement, rangee ou mise de cote, n'y est pas ; `None` : toute la compagnie.
/// - `lire` : ce que le lecteur tire d'une paie reprise qui reste, APRES la garde et l'etablissement : sa paie rangee
///   (`importe::Importe::paie`, un etat) ou ce que lisent les montants de l'annee (`RepriseDeLAnnee`) ; ou une paie
///   mise de cote (`Err`, une nature a dire pour un etat). Une reprise qu'il ne lit pas ne le refuse donc pas.
///
/// Rend les paies d'ici, les reprises lues et les paies mises de cote.
pub fn paies_du_mois_de<T>(
    ctx: &Contexte, mois: Mois, nic: Option<&droit::fiche::Nic>, ici: (Vec<Paie>, Vec<PaieDeCote>),
    lire: &dyn Fn(&crate::importe::Importe, &crate::importe::PaieVersee) -> R<Result<T, PaieDeCote>>,
) -> R<(Vec<Paie>, Vec<T>, Vec<PaieDeCote>)> {
    let (mut validees, mut de_cote) = ici;
    let importes = crate::importe::du_mois(&ctx.lu, mois)?;
    // La garde du doublon : l'etablissement de la paie d'ici qui paie le contrat de la reprise, s'il y en a une.
    let ici: Vec<(IdentiteDePaie, Option<droit::fiche::Nic>)> = validees
        .iter()
        .map(|p| (IdentiteDePaie::d_une_paie(p), p.salarie.etablissement.clone()))
        .chain(de_cote.iter().filter_map(|d| Some((d.identite_d_ici()?, d.etablissement.clone()))))
        .collect();
    let paye_ici = |piece: Option<IdentiteDePaie>| -> Option<Option<droit::fiche::Nic>> {
        let piece = piece?;
        ici.iter().find(|(i, _)| piece.payee_par(i)).map(|(_, e)| e.clone())
    };
    let mut doublons = Vec::new();
    let mut a_lire = Vec::new();
    for i in &importes {
        let Some(p) = i.paies().get(&mois) else { continue };
        match paye_ici(i.identite_de_la_paie(p)) {
            Some(etablissement) => {
                let mut d = i.mise_de_cote(ctx, mois, p, PourquoiDeCote::PayeeDeuxFois)?;
                d.etablissement = etablissement;
                doublons.push(d);
            }
            None => a_lire.push((i, p)),
        }
    }
    de_cote.extend(doublons);
    // L'etablissement `nic` : la fiche Employeur du mois ne se lit que s'il y a quelque chose a ranger.
    if let Some(nic) = nic.filter(|_| !(validees.is_empty() && a_lire.is_empty() && de_cote.is_empty())) {
        let ent = ctx.du_mois(mois)?.entreprise;
        let est_de = |dit: Option<&droit::fiche::Nic>, nom: Option<&str>| droit::bareme::est_de_l_etablissement(&ent, dit, nom, nic);
        let mut garder = Vec::new();
        for p in validees {
            if droit::bareme::salarie_de_l_etablissement(&ent, &p.salarie, nic)? {
                garder.push(p);
            }
        }
        validees = garder;
        // Une paie reprise est de l'etablissement que sa DSN declare (`PaieVersee::etablissement` ; vide, le siege), comme
        // sa paie rangee (`Importe::paie`).
        let mut garder = Vec::new();
        for (i, p) in a_lire {
            let nom = i.objet().carte().salarie.as_ref().map(|s| s.to_string());
            if est_de(p.etablissement_dans(&ent).as_ref(), nom.as_deref())? {
                garder.push((i, p));
            }
        }
        a_lire = garder;
        let mut garder = Vec::new();
        for d in de_cote {
            let nom = d.salarie.as_ref().map(|s| s.to_string());
            if est_de(d.etablissement.as_ref(), nom.as_deref())? {
                garder.push(d);
            }
        }
        de_cote = garder;
    }
    let mut reprises = Vec::new();
    for (i, p) in a_lire {
        match lire(i, p)? {
            Ok(r) => reprises.push(r),
            Err(d) => de_cote.push(d),
        }
    }
    Ok((validees, reprises, de_cote))
}

/// UNE PAIE DU MOIS, CE QUE LIT UN ETAT : la paie ecrite d'un engagement valide, ou celle d'un engagement importe, que
/// ses pieces disent (`importe::PaieImportee` : un montant qu'elles taisent est vide). Ce qu'elles ont en commun se lit
/// par les memes noms ; un montant se lit `Option` : toujours dit pour une paie validee, dit ou non pour une importee.
/// L'ecart qu'une DSN du mois porte d'un mois d'avant (`EcartDeclare`) s'y lit de meme, chaque montant en difference.
#[derive(Debug, Clone)]
pub enum PaieDuMois {
    Validee(Paie),
    Importee(crate::importe::PaieImportee),
    Ecart(Box<EcartDeclare>),
}

/// UNE LIGNE DE REMUNERATION D'UNE PAIE DU MOIS, telle qu'un etat la lit, sans recopie : la ligne de remuneration que le
/// calcul rend (`LigneBrut`, elle dit ce qu'elle paie) ; d'un bulletin importe, celle que l'import a rattachee a sa
/// rubrique (`LigneRattachee`, ce qu'elle paie quand le bulletin l'imprime), ou une ligne qu'il n'a pas rattachee,
/// telle qu'il l'imprime (`importe::LigneImprimee` : son libelle, son montant).
#[derive(Debug, Clone, Copy)]
pub enum RemunerationDuMois<'a> {
    Calculee(&'a crate::calcul::LigneBrut),
    Rattachee(&'a crate::calcul::LigneRattachee),
    Imprimee(&'a crate::importe::LigneImprimee),
}

/// UNE LIGNE DE COTISATION D'UNE PAIE DU MOIS, telle qu'un etat la lit, sans recopie : celle du calcul
/// (`LigneCotisation`, tout y est dit, et elle compte dans les totaux de la paie), ou celle que le bulletin importe
/// imprime (`importe::CotisationImprimee`, ce qu'il ne dit pas est vide).
#[derive(Debug, Clone, Copy)]
pub enum CotisationDuMois<'a> {
    Calculee(&'a crate::calcul::LigneCotisation),
    Imprimee(&'a crate::importe::CotisationImprimee),
}

impl CotisationDuMois<'_> {
    /// Sa cotisation (ou le regroupement que l'import a donne a la ligne d'un bulletin) ; `None` : une ligne d'un bulletin
    /// importe que l'import n'a pas qualifiee.
    pub fn cotisation(&self) -> Option<crate::ecarts::RegroupementDeComparaison> {
        match self {
            CotisationDuMois::Calculee(l) => Some(crate::ecarts::RegroupementDeComparaison::Cotisation(l.id.clone())),
            CotisationDuMois::Imprimee(l) => l.cotisation.clone(),
        }
    }

    pub fn libelle(&self) -> &str {
        match self {
            CotisationDuMois::Calculee(l) => &l.libelle,
            CotisationDuMois::Imprimee(l) => &l.libelle,
        }
    }

    /// Sa base, dans la grandeur que sa cotisation compte ; `None` : un bulletin importe qui ne l'imprime pas.
    pub fn base(&self) -> Option<crate::calcul::BaseDeCotisation> {
        match self {
            CotisationDuMois::Calculee(l) => Some(l.base),
            CotisationDuMois::Imprimee(l) => l.base,
        }
    }

    pub fn taux_salarie(&self) -> Option<socle::grandeurs::Taux> {
        match self {
            CotisationDuMois::Calculee(l) => l.taux_sal,
            CotisationDuMois::Imprimee(l) => l.taux_salarie,
        }
    }

    pub fn taux_employeur(&self) -> Option<socle::grandeurs::Taux> {
        match self {
            CotisationDuMois::Calculee(l) => l.taux_pat,
            CotisationDuMois::Imprimee(l) => l.taux_employeur,
        }
    }

    /// Sa part salariale ; `None` : la colonne qu'un bulletin importe laisse vide.
    pub fn montant_salarie(&self) -> Option<Montant> {
        match self {
            CotisationDuMois::Calculee(l) => Some(l.montant_sal),
            CotisationDuMois::Imprimee(l) => l.montant_salarie,
        }
    }

    /// Sa part patronale ; `None` : la colonne qu'un bulletin importe laisse vide.
    pub fn montant_employeur(&self) -> Option<Montant> {
        match self {
            CotisationDuMois::Calculee(l) => Some(l.montant_pat),
            CotisationDuMois::Imprimee(l) => l.montant_employeur,
        }
    }
}

impl PaieDuMois {
    pub fn engagement(&self) -> &crate::Engagement {
        match self {
            PaieDuMois::Validee(p) => &p.engagement,
            PaieDuMois::Importee(p) => &p.engagement,
            PaieDuMois::Ecart(e) => &e.apres.engagement,
        }
    }

    pub fn salarie(&self) -> &droit::fiche::SalarieDuContrat {
        match self {
            PaieDuMois::Validee(p) => &p.salarie,
            PaieDuMois::Importee(p) => &p.salarie,
            PaieDuMois::Ecart(e) => &e.apres.salarie,
        }
    }

    pub fn spectacle(&self) -> Option<&droit::fiche::Spectacle> {
        match self {
            PaieDuMois::Validee(p) => p.spectacle.as_ref(),
            PaieDuMois::Importee(p) => p.spectacle.as_ref(),
            PaieDuMois::Ecart(e) => e.apres.spectacle.as_ref(),
        }
    }

    /// SANS PAIE : un engagement valide sans ligne (`Engagement::sans_paie`), ou une paie importee dont aucune ligne n'est
    /// rattachee a une rubrique. Un ecart est toujours une paie : la DSN qui le porte le declare.
    pub fn sans_paie(&self) -> bool {
        match self {
            PaieDuMois::Validee(p) => p.sans_paie(),
            PaieDuMois::Importee(p) => p.remuneration.iter().all(|(_, r)| r.is_none()),
            PaieDuMois::Ecart(_) => false,
        }
    }

    /// La paie importee, ou `None` pour une paie validee ou un ecart.
    pub fn importee(&self) -> Option<&crate::importe::PaieImportee> {
        match self {
            PaieDuMois::Importee(p) => Some(p),
            PaieDuMois::Validee(_) | PaieDuMois::Ecart(_) => None,
        }
    }

    /// La paie validee, ou `None` pour une paie importee ou un ecart.
    pub fn validee(&self) -> Option<&Paie> {
        match self {
            PaieDuMois::Validee(p) => Some(p),
            PaieDuMois::Importee(_) | PaieDuMois::Ecart(_) => None,
        }
    }

    /// L'ecart qu'une DSN du mois porte, ou `None` pour une paie.
    pub fn ecart(&self) -> Option<&EcartDeclare> {
        match self {
            PaieDuMois::Ecart(e) => Some(e),
            PaieDuMois::Validee(_) | PaieDuMois::Importee(_) => None,
        }
    }

    /// Un montant de la paie : celui d'une paie validee (`validee`), celui que les pieces d'une importee disent
    /// (`importee`), ou, d'un ecart, la difference du montant de la paie validee entre ce que sa DSN declare et la
    /// precedente declaree.
    fn montant(&self, validee: fn(&Paie) -> Montant, importee: fn(&crate::importe::PaieImportee) -> Option<Montant>) -> Option<Montant> {
        match self {
            PaieDuMois::Validee(p) => Some(validee(p)),
            PaieDuMois::Importee(p) => importee(p),
            PaieDuMois::Ecart(e) => Some(validee(&e.apres) - validee(&e.avant)),
        }
    }

    // LE BRUT, LES COTISATIONS, LES NETS ET LE COUT d'une paie validee comptent les rappels de salaire verses avec elle
    // (`calcul::Contenu::rappels`) : le livre et le virement du mois les versent avec elle.
    pub fn brut(&self) -> Option<Montant> {
        self.montant(|p| p.brut + p.rappels.iter().map(|r| r.brut).sum::<Montant>(), |p| p.brut)
    }

    pub fn total_sal(&self) -> Option<Montant> {
        self.montant(|p| p.total_sal + p.rappels.iter().map(|r| r.total_sal).sum::<Montant>(), |p| p.total_sal)
    }

    pub fn total_pat(&self) -> Option<Montant> {
        self.montant(|p| p.total_pat + p.rappels.iter().map(|r| r.total_pat).sum::<Montant>(), |p| p.total_pat)
    }

    pub fn net_a_payer(&self) -> Option<Montant> {
        self.montant(|p| p.net_a_payer + crate::rappel::RappelCotise::net_a_payer_de(&p.rappels), |p| p.net_a_payer)
    }

    pub fn net_imposable(&self) -> Option<Montant> {
        self.montant(|p| p.net_imposable + crate::rappel::RappelCotise::net_imposable_de(&p.rappels), |p| p.net_imposable)
    }

    pub fn cout_employeur(&self) -> Option<Montant> {
        self.montant(|p| p.cout_employeur + p.rappels.iter().map(|r| r.cout_employeur).sum::<Montant>(), |p| p.cout_employeur)
    }

    pub fn plafond(&self) -> Option<Montant> {
        self.montant(|p| p.plafond, |p| p.plafond)
    }

    /// L'assiette de la CSG : celle du calcul, ou celle que les pieces disent ; une assiette en heures se refuse.
    pub fn base_csg(&self) -> R<Option<Montant>> {
        match self {
            PaieDuMois::Validee(p) => Ok(Some(p.base_csg)),
            PaieDuMois::Importee(p) => p.bases.get(&droit::assiette::Assiette::Csg).map(|b| b.en_euros(droit::assiette::Assiette::Csg)).transpose(),
            PaieDuMois::Ecart(e) => Ok(Some(e.apres.base_csg - e.avant.base_csg)),
        }
    }

    /// Les assiettes, chacune dans ce qu'elle compte : celles du calcul, ou celles que les pieces disent.
    pub fn bases(&self) -> &BTreeMap<droit::assiette::Assiette, crate::calcul::BaseDeCotisation> {
        match self {
            PaieDuMois::Validee(p) => &p.bases,
            PaieDuMois::Importee(p) => &p.bases,
            PaieDuMois::Ecart(e) => &e.bases,
        }
    }

    /// Les lignes de cotisation, telles que le bulletin les imprime : celles du calcul, ou celles du bulletin importe ;
    /// d'un ecart, chaque ligne en difference (celles des rappels comprises).
    pub fn cotisations(&self) -> Vec<CotisationDuMois<'_>> {
        match self {
            PaieDuMois::Validee(p) => p.lignes.iter().map(CotisationDuMois::Calculee).collect(),
            PaieDuMois::Importee(p) => p.lignes.iter().map(CotisationDuMois::Imprimee).collect(),
            PaieDuMois::Ecart(e) => e.lignes.iter().map(CotisationDuMois::Calculee).collect(),
        }
    }

    /// LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE (`calcul::Contenu::rappels`), que comptent son brut, ses cotisations et
    /// ses nets ; aucun pour une paie importee, ni pour un ecart, dont les lignes comptent deja ceux des deux paies.
    pub fn rappels(&self) -> &[crate::rappel::RappelCotise] {
        match self {
            PaieDuMois::Validee(p) => &p.rappels,
            PaieDuMois::Importee(_) | PaieDuMois::Ecart(_) => &[],
        }
    }

    /// L'ACTIVITE DE LA PAIE (cachets, heures, jours de travail remunere) : celle que son engagement compte, ou, pour
    /// une paie importee, celle que les pieces disent du mois (`importe::Importe::activite_du_mois`, la seule regle),
    /// chaque mesure qu'elles taisent vide.
    pub fn activite(&self) -> crate::importe::ActiviteDuMois {
        match self {
            PaieDuMois::Validee(p) => crate::importe::ActiviteDuMois { cachets: Some(p.engagement.cachets), heures: p.engagement.heures, jours: Some(p.engagement.jours) },
            PaieDuMois::Importee(p) => p.activite,
            PaieDuMois::Ecart(e) => {
                let (a, b) = (&e.apres.engagement, &e.avant.engagement);
                // Des heures qu'une seule des deux paies declare comptent entieres, de leur signe.
                let heures = match (a.heures, b.heures) {
                    (Some(x), Some(y)) => Some(x - y),
                    (Some(x), None) => Some(x),
                    (None, Some(y)) => Some(socle::grandeurs::Heures::ZERO - y),
                    (None, None) => None,
                };
                crate::importe::ActiviteDuMois { cachets: Some(a.cachets - b.cachets), heures, jours: Some(a.jours - b.jours) }
            }
        }
    }

    /// LES HEURES DE LA PAIE POUR LES ANNEXES 8 ET 10 (un cachet compte pour les heures que sa rubrique declare) : celles
    /// que le calcul a sommees (`heures_travaillees`), ou celles des lignes rattachees du bulletin importe
    /// (`PaieImportee::heures_annexes`) ; `None` pour une paie importee dont aucune ligne n'est rattachee a une rubrique.
    /// Ce ne sont pas les heures de son engagement (`Engagement::heures`, celles que la DSN declare : sans les cachets).
    pub fn heures_annexes(&self) -> Option<socle::grandeurs::Heures> {
        match self {
            PaieDuMois::Validee(p) => Some(p.heures_travaillees),
            PaieDuMois::Importee(p) => p.heures_annexes,
            PaieDuMois::Ecart(e) => Some(e.apres.heures_travaillees - e.avant.heures_travaillees),
        }
    }

    /// Les lignes de remuneration, dans l'ordre du bulletin : celles du calcul, ou celles du bulletin importe.
    pub fn remuneration(&self) -> Vec<RemunerationDuMois<'_>> {
        match self {
            PaieDuMois::Validee(p) => p.remuneration.iter().map(RemunerationDuMois::Calculee).collect(),
            PaieDuMois::Importee(p) => p
                .remuneration
                .iter()
                .map(|(imprimee, rattachee)| match rattachee {
                    Some(r) => RemunerationDuMois::Rattachee(r),
                    None => RemunerationDuMois::Imprimee(imprimee),
                })
                .collect(),
            // Celles de la paie que sa DSN declare, puis celles de la precedente declaree, de signe oppose.
            PaieDuMois::Ecart(e) => e.remuneration.iter().map(RemunerationDuMois::Calculee).collect(),
        }
    }
}

/// CE QUE LE GESTE A LU D'UN MOIS DU SALARIE `salarie` (la cle de sa fiche), SANS RELIRE AUCUNE PAIE (`lu_du_mois`) : la
/// saisie du mois et les engagements valides du salarie (`engagements_valides_du_mois`, sous la validation en cours),
/// dans l'ordre de l'ecran, chacun avec sa paie ecrite, ou son refus (`ecrite`) ; ses paies reprises d'un ancien
/// logiciel. Un engagement en saisie n'y est pas : ce qui n'est pas valide n'est pas paye. Pendant une validation, les
/// mois que son engagement a deja calcules s'y lisent comme ecrits (`EnValidation`). Chaque part garde son refus a elle.
/// S'en tire le passe du mois (`passe_du_mois`).
pub(crate) struct LuDUnMois {
    mois: Mois,
    salarie: IdSalarie,
    /// Le contexte du mois (`Contexte::du_mois`), auquel tout se lit.
    ctx: Contexte,
    engagements: R<Engagements>,
    reprises: R<Vec<crate::importe::PaieReprise>>,
}

/// La saisie d'un mois, quand il en a une, et les engagements valides du salarie qu'on y lit, avec leur rang et leur paie,
/// ecrite, ou son refus (`engagements_valides_du_mois`, `ecrite`).
type Engagements = (Option<Arc<crate::saisie::VueDuMois>>, Vec<(RangDansLeMois, Valide, R<Arc<PaieEcrite>>)>);

/// CE QUE LE GESTE A LU DU PASSE DE SES SALARIES (`disque::forme::une_fois_par_geste`, sur le dossier de la compagnie :
/// ce que le geste y ecrit, sur le disque ou dans un brouillon, le defait) : chaque mois d'un salarie, sous ce dont sa
/// lecture depend (`cle_du_mois`), lu (`lu_du_mois`) puis relu (`passe_du_mois`) une fois par geste. S'en servent le
/// remplisseur du panier (`variables::panier`) et la derniere paie d'un contrat fini, base de son versement de rappels (`derniere_paie`) : une paie
/// validee ne s'y relit qu'une fois par geste, quel que soit son lecteur.
#[derive(Default)]
struct LuDuGeste {
    lus: std::sync::Mutex<std::collections::HashMap<String, Arc<LuDUnMois>>>,
    passes: std::sync::Mutex<std::collections::HashMap<String, Arc<crate::variables::PasseDUnMois>>>,
    apports: std::sync::Mutex<std::collections::HashMap<String, Arc<crate::annee::ApportsDUnMois>>>,
    mois_d_avant: std::sync::Mutex<std::collections::HashMap<String, R<EnValidation>>>,
}

/// LA CLE DE CE QUE LE GESTE LIT DE `mois` POUR `salarie` : le mois, le salarie, ce que le contexte du mois prend au
/// calcul (`Contexte::ce_que_prend_un_calcul`, que le contexte du mois tient de `ctx` tel quel : elle se forme sans le
/// construire) et le numero de l'etat de la validation `validation` (`EnValidation`). Ce qu'une autre lecture a lu ne
/// se sert donc ni apres une ecriture, ni sous un autre contexte, ni sous un autre etat de la validation. Le contexte du
/// mois ne se construit que pour lire ce que le geste n'a pas encore (`Contexte::du_mois`).
fn cle_du_mois(ctx: &Contexte, mois: Mois, salarie: &IdSalarie, validation: &EnValidation) -> String {
    format!("{}|{}|{}|{}", mois, salarie, ctx.ce_que_prend_un_calcul(), validation.numero)
}

/// CE QUE LE GESTE A LU DE `mois` POUR LE SALARIE `salarie` (`LuDUnMois`), une fois par geste, au contexte de ce mois
/// quel que soit le jour de qui le demande.
fn lu_du_mois(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<LuDUnMois>> {
    let cle = cle_du_mois(ctx, mois, salarie, compagnie.validation());
    let geste = disque::forme::une_fois_par_geste(&ctx.racine, || Ok(LuDuGeste::default()))?;
    if let Some(lu) = socle::memoire::tenu(&geste.lus).get(&cle) {
        return Ok(lu.clone());
    }
    let lu = Arc::new(LuDUnMois::lire(ctx.du_mois(mois)?, compagnie, mois, salarie));
    let gardee = socle::memoire::tenu(&geste.lus).entry(cle).or_insert(lu).clone();
    Ok(gardee)
}

/// LE PASSE DE `mois` DU SALARIE `salarie` (`variables::PasseDUnMois`), tel que le panier d'une paie le recoit
/// (`variables::panier`) : ce que le geste en a lu (`lu_du_mois`), ses paies relues, une fois par geste.
pub(crate) fn passe_du_mois(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<crate::variables::PasseDUnMois>> {
    compagnie.noter(|| crate::affiches::Question::PasseDuMois { mois, salarie: salarie.clone() }, || passe_du_mois_lu(ctx, compagnie, mois, salarie))
}

fn passe_du_mois_lu(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<crate::variables::PasseDUnMois>> {
    let cle = cle_du_mois(ctx, mois, salarie, compagnie.validation());
    let geste = disque::forme::une_fois_par_geste(&ctx.racine, || Ok(LuDuGeste::default()))?;
    if let Some(p) = socle::memoire::tenu(&geste.passes).get(&cle) {
        return Ok(p.clone());
    }
    let passe = Arc::new(lu_du_mois(ctx, compagnie, mois, salarie)?.passe(compagnie));
    let gardee = socle::memoire::tenu(&geste.passes).entry(cle).or_insert(passe).clone();
    Ok(gardee)
}

/// CE QUE `mois` A APPORTE A L'ANNEE DU SALARIE `salarie` (`annee::ApportsDUnMois`), tel que le panier d'une paie le
/// recoit (`variables::panier_de_l_annee`), une fois par geste, sous la meme cle que son passe (`cle_du_mois`).
pub(crate) fn apports_du_mois(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<crate::annee::ApportsDUnMois>> {
    compagnie.noter(|| crate::affiches::Question::ApportsDuMois { mois, salarie: salarie.clone() }, || apports_du_mois_lu(ctx, compagnie, mois, salarie))
}

fn apports_du_mois_lu(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<crate::annee::ApportsDUnMois>> {
    let cle = cle_du_mois(ctx, mois, salarie, compagnie.validation());
    let geste = disque::forme::une_fois_par_geste(&ctx.racine, || Ok(LuDuGeste::default()))?;
    if let Some(a) = socle::memoire::tenu(&geste.apports).get(&cle) {
        return Ok(a.clone());
    }
    let apports = Arc::new(lire_les_apports(&ctx.du_mois(mois)?, compagnie, mois, salarie));
    let gardee = socle::memoire::tenu(&geste.apports).entry(cle).or_insert(apports).clone();
    Ok(gardee)
}

/// CE QUE `mois` A APPORTE A L'ANNEE DU SALARIE `salarie`, au contexte `ctx` de ce mois, sans relire une paie : ses
/// engagements valides du mois (`engagements_valides_du_mois`, la validation en cours comprise), chacun par son apport
/// (`Valide::apport`) ; ses versements de rappels (`paies::versements_du_salarie`), chacun sur la derniere paie de son
/// contrat (`derniere_paie`) ; ses paies reprises d'un ancien logiciel. Chaque lecture retient comme le passe du mois
/// (`LuDUnMois`) : toutes ses paies pour ce qui est verse ; celles qui se regularisent et tous ses versements pour le
/// plafond (une paie au chapitre refuse dont le calcul ne se regulariserait pas ne refuse rien,
/// `se_regularise_sans_page`) ; ses contrats d'intermittent pour la retraite. Un mois dont les paies n'ont pas encore leur
/// fichier des apports (`paies::sans_apports`) refuse : la page est a recalculer.
fn lire_les_apports(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> crate::annee::ApportsDUnMois {
    use crate::annee::VerseeDansLAnnee;
    type Lus = (Vec<(Valide, R<crate::annee::ApportALAnnee>)>, Vec<(R<Objet>, crate::rappel::VersementDeRappels)>);
    let lus = (|| -> R<Lus> {
        if crate::paies::sans_apports(&ctx.racine, mois)? {
            return Err(page_a_recalculer(mois));
        }
        let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let valides = match stock.vue_lue(mois)? {
            Some(_) => engagements_valides_du_mois(&ctx.lu, &stock, mois, Some(salarie), compagnie.validation())?,
            None => Vec::new(),
        };
        let valides = valides.into_iter().map(|(_, v)| {
            let a = v.apport(&ctx.racine, mois);
            (v, a)
        });
        let mut versements = Vec::new();
        for (numero, v) in crate::paies::versements_du_salarie(&ctx.racine, mois, salarie)? {
            let Some(fait) = v.valide else { continue };
            versements.push((contrat_fini(ctx, stock.du_contrat(salarie, &numero), salarie, &numero, mois), fait));
        }
        Ok((valides.collect(), versements))
    })();
    let versements = |garder: &dyn Fn(&Objet) -> R<bool>, sans_page: &dyn Fn(&Objet) -> R<bool>, ajouter: &dyn Fn(&mut droit::plafond::AnneeAnterieure, &Paie) -> R<()>| -> R<Vec<droit::plafond::AnneeAnterieure>> {
        let mut out = Vec::new();
        for (o, fait) in &lus.as_ref().map_err(Clone::clone)?.1 {
            let o = o.clone()?;
            if !garder(&o)? {
                continue;
            }
            match derniere_paie(ctx, compagnie, &o, mois) {
                Ok(p) => {
                    let mut a = droit::plafond::AnneeAnterieure::debut();
                    ajouter(&mut a, &fait.en_paie(&p, mois))?;
                    out.push(a);
                }
                Err(e) if e.refuse_un_chapitre() && !sans_page(&o)? => {}
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    };
    let versees = (|| -> R<Vec<VerseeDansLAnnee>> {
        let (valides, _) = lus.as_ref().map_err(Clone::clone)?;
        let mut ici = Vec::new();
        let mut paies = Vec::new();
        for (v, a) in valides {
            let a = a.clone()?;
            ici.push(IdentiteDePaie { salarie: salarie.clone(), numero: v.objet().carte().numero.clone(), periode: a.periode });
            paies.push(VerseeDansLAnnee::Validee(Box::new(a)));
        }
        for r in compagnie.reprises_du_salarie(mois, salarie)? {
            let piece = IdentiteDePaie::d_une_piece(salarie.clone(), r.numero.clone(), r.paie.periode);
            if !ici.iter().any(|i| piece.payee_par(i)) {
                paies.push(VerseeDansLAnnee::Reprise(r));
            }
        }
        Ok(paies)
    })();
    let regularisees = (|| -> R<Vec<droit::plafond::AnneeAnterieure>> {
        let mut out = Vec::new();
        for (v, a) in &lus.as_ref().map_err(Clone::clone)?.0 {
            match a {
                Ok(a) => out.push(a.plafond),
                Err(e) if e.refuse_un_chapitre() && !se_regularise_sans_page(ctx, mois, v.objet())? => {}
                Err(e) => return Err(e.clone()),
            }
        }
        out.extend(versements(&|_| Ok(true), &|o| se_regularise_sans_page(ctx, o.dernier_mois()?.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Fin))?, o), &crate::calcul::ajouter_a_l_annee)?);
        Ok(out)
    })();
    let intermittentes = (|| -> R<Vec<droit::plafond::AnneeAnterieure>> {
        let mut out = Vec::new();
        for (v, a) in &lus.as_ref().map_err(Clone::clone)?.0 {
            if contrat_intermittent(v.objet())? {
                out.push(a.clone()?.retraite.ok_or_else(|| socle::refus!(socle::du_logiciel!("{} : la paie d'intermittent de {} ne dit pas ce qu'elle apporte à l'année de sa retraite."), qui_de(ctx, v.objet()), mois))?);
            }
        }
        out.extend(versements(&contrat_intermittent, &|_| Ok(true), &crate::calcul::ajouter_a_la_retraite_de_l_annee)?);
        Ok(out)
    })();
    // Ce que chaque paie validee compte pour la limite de la prevoyance : ce que son apport porte ; un apport ecrit avant
    // qu'il le porte, ce que sa page a ecrit, lu ici une fois, sans la recalculer ni la reecrire
    // (`annee::EcritALaLimite::de_la_page`). Toute paie compte pour la limite (sa remuneration, ses contributions) : un
    // chapitre refuse, une page a recalculer ou une page qui ne se lit pas garde son refus, qui la nomme, et seul le calcul
    // qui compte la limite le rend (`conges::prevoyance_des_mois_anterieurs`), comme le plafond d'une paie qui se
    // regularise (`regularisees`). Rien ne se compte zero.
    let prevoyance = (|| -> R<Vec<R<crate::annee::ALaLimite>>> {
        let mut out = Vec::new();
        for (v, a) in &lus.as_ref().map_err(Clone::clone)?.0 {
            let compte = match a {
                Ok(crate::annee::ApportALAnnee { prevoyance: Some(c), .. }) => Ok(crate::annee::ALaLimite::Apport(*c)),
                Ok(_) => v.page_ecrite(&ctx.racine, mois).and_then(|page| crate::annee::EcritALaLimite::de_la_page(&page.paie, mois.annee())).map(crate::annee::ALaLimite::Page),
                Err(e) => Err(e.clone()),
            };
            out.push(compte.map_err(|e| e.reformuler(|p| format!("la paie de {} : {}", qui_de(ctx, v.objet()), p))));
        }
        Ok(out)
    })();
    crate::annee::ApportsDUnMois { versees, regularisees, intermittentes, prevoyance }
}

/// LA PAGE QUI MANQUE A UN CHAPITRE : celui d'une validation de l'ancienne forme, que la marche d'apres la mise a jour
/// (`apres_une_mise_a_jour`) n'a pas encore ecrit. Son refus reste sur ce chapitre (`Echec::refuse_un_chapitre`) : la
/// compagnie se lit, et les autres paies du mois partent.
fn page_a_recalculer(mois: Mois) -> Echec {
    socle::echec::erreur(
        socle::echec::Classe::ChapitreARecalculer,
        socle::mots!("Paie {} : pas encore recalculée depuis la mise à jour du logiciel. Ouvrez le logiciel pour la recalculer.", socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee))),
    )
}

/// LA PAIE DE `mois` DE L'ENGAGEMENT VALIDE `o`, DONT LE CHAPITRE EST ECRIT REFUSE (`Echec::refuse_un_chapitre`), SE
/// REGULARISERAIT-ELLE ? Sur ce que son calcul lirait (`calcul::fiche_de_l_engagement`) : l'emploi de la carte
/// (`emploi_de_la_carte`, qui l'emporte sur la fiche, `droit::emplois::emploi_de`), ou la fiche du salarie au debut du
/// contrat, ou, paye au mois, au debut de chaque periode ou sa paie se coupe pour la fiche (`periodes::jours_de_la_fiche`,
/// ce que `periodes::bornes` coupe) : seule celle d'un artiste ne se regularise pas (`droit::plafond::se_regularise`). Une
/// paie qui ne se calcule pas ne ferme donc pas le plafond d'un autre mois (`lire_les_apports`). Seul l'emploi que la carte
/// porte aujourd'hui se lit : un avenant qui change l'emploi en cours de mois n'y coupe rien, ce qui ne joue que quand le
/// calcul de la paie refuse. Le versement d'un rappel sur un contrat fini, dont la derniere paie a un chapitre refuse,
/// se lit de meme, au dernier mois du contrat : celui d'un artiste n'entre pas dans la masse, et ne la ferme donc pas.
fn se_regularise_sans_page(ctx: &Contexte, mois: Mois, o: &Objet) -> R<bool> {
    let carte = o.carte();
    let qui = crate::salarie_nomme(ctx, carte.salarie.as_ref());
    let regularise = |s: droit::fiche::Statut| droit::plafond::se_regularise(s == droit::fiche::Statut::Artiste);
    if let Some(s) = crate::emploi_de_la_carte(ctx, carte, &qui)?.ecrit.statut {
        return Ok(regularise(s));
    }
    let cle = crate::conges::salarie_de(carte)?;
    let contrat = carte.contrat()?.ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
    let jours = if carte.mensuelle()? {
        let payee = crate::contrat_dans_le_mois(&contrat, mois, &qui)?;
        droit::periodes::decouper(payee, crate::periodes::jours_de_la_fiche(ctx, cle, &payee)?)?.iter().map(|p| p.debut()).collect()
    } else {
        vec![contrat.debut()]
    };
    for j in jours {
        if regularise(crate::calcul::statut_de(&ctx.salarie_au(cle, &j)?.champs)?) {
            return Ok(true);
        }
    }
    Ok(false)
}

impl LuDUnMois {
    /// Lit `mois` pour le salarie `salarie`, au contexte `ctx` de ce mois.
    fn lire(ctx: Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> LuDUnMois {
        let engagements = (|| -> R<Engagements> {
            let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
            let saisie = stock.vue_lue(mois)?;
            let valides = match &saisie {
                Some(_) => engagements_valides_du_mois(&ctx.lu, &stock, mois, Some(salarie), compagnie.validation())?,
                None => Vec::new(),
            };
            let valides = valides.into_iter().map(|(i, v)| {
                let e = v.page_ecrite(&ctx.racine, mois);
                (i, v, e)
            });
            Ok((saisie, valides.collect()))
        })();
        let reprises = compagnie.reprises_du_salarie(mois, salarie);
        LuDUnMois { mois, salarie: salarie.clone(), ctx, engagements, reprises }
    }

    /// TOUTES SES PAIES VALIDEES, RELUES (`relues`) : un engagement dont la paie ne se lit ni ne se calcule refuse.
    fn validees(&self, relues: &BTreeMap<RangDansLeMois, R<Paie>>) -> R<Vec<Paie>> {
        let mut paies = Vec::new();
        for (i, _, e) in &self.engagements.as_ref().map_err(Clone::clone)?.1 {
            e.clone()?;
            paies.push(relues.get(i).cloned().ok_or_else(|| socle::refus!("la relecture du mois n'a pas cette paie"))??);
        }
        Ok(paies)
    }

    /// LE PASSE DE CE MOIS (`variables::PasseDUnMois`) : chaque paie validee relue telle qu'elle a ete validee
    /// (`Valide::paie`, une fois), puis ce qui lui a ete verse.
    fn passe(&self, compagnie: &crate::variables::VariablesDeLaCompagnie) -> crate::variables::PasseDUnMois {
        let mut relues = BTreeMap::new();
        if let Ok((Some(saisie), valides)) = &self.engagements {
            for (i, v, e) in valides {
                let relue = e.clone().and_then(|e| Valide { en_cours: Some((self.mois, Ok(e))), ..v.clone() }.paie(&self.ctx, compagnie, saisie, *i));
                relues.insert(*i, relue);
            }
        }
        let validees = self.validees(&relues);
        let versees = match &validees {
            Ok(v) => self.versees(v),
            Err(e) => Err(e.clone()),
        };
        crate::variables::PasseDUnMois { validees, versees, relues }
    }

    /// CE QUE L'EMPLOYEUR LUI A VERSE CE MOIS, TEL QU'UN CALCUL D'UN AUTRE MOIS LE LIT (`PaieAnterieure`) : ses paies
    /// validees `validees`, puis ses paies reprises d'un ancien logiciel, telles que leurs pieces les disent
    /// (`importe::reprises_du_salarie`). Les textes que ces calculs appliquent parlent de la remuneration versee, quel que
    /// soit le logiciel qui l'a calculee : les paies de l'ancien logiciel y comptent comme les siennes. Le lisent, par le
    /// panier (`variables::VariablesDUnePaie::versees`) : le salaire des indemnites journalieres
    /// (`maintien::ij_de_principe`), le salaire de reference et la remuneration du contrat du solde de tout compte
    /// (`solde`), les cumuls de l'annee civile (`conges::cumul_de_l_annee`, les transports, les kilometres) et le calcul
    /// d'une paie. Le compteur de conges ne lit que les validees : ce que l'ancien logiciel en avait, la fiche le reprend
    /// (`conges_reprise`).
    ///
    /// CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS (`IdentiteDePaie::payee_par`) : une paie reprise qu'une paie validee ici
    /// paie aussi n'est pas lue ; la paie d'ici fait foi.
    fn versees(&self, validees: &[Paie]) -> R<Vec<PaieAnterieure>> {
        let reprises = self.reprises.as_ref().map_err(Clone::clone)?;
        let ici: Vec<IdentiteDePaie> = validees.iter().map(IdentiteDePaie::d_une_paie).collect();
        let a_lire = reprises.iter().filter(|r| {
            let piece = IdentiteDePaie::d_une_piece(self.salarie.clone(), r.numero.clone(), r.paie.periode);
            !ici.iter().any(|i| piece.payee_par(i))
        });
        let mut paies: Vec<PaieAnterieure> = validees.iter().cloned().map(PaieAnterieure::Validee).collect();
        paies.extend(a_lire.cloned().map(PaieAnterieure::Reprise));
        Ok(paies)
    }

    /// La paie relue de l'engagement `o` (sa place) dans ce mois, telle qu'elle a ete validee, prise au passe du mois
    /// (`passe`, ou elle s'est relue une fois). Seule la paie de `o` refuse.
    fn relue_de(&self, passe: &crate::variables::PasseDUnMois, o: &Objet) -> R<Option<Paie>> {
        let (_, valides) = self.engagements.as_ref().map_err(Clone::clone)?;
        let Some((i, _, _)) = valides.iter().find(|(_, v, _)| v.objet().place == o.place) else { return Ok(None) };
        Ok(Some(passe.relues.get(i).cloned().ok_or_else(|| socle::refus!("la relecture du mois n'a pas cette paie"))??))
    }
}

/// Un contrat d'intermittent : il n'est pas paye au mois.
fn contrat_intermittent(o: &Objet) -> R<bool> {
    Ok(!o.carte().mensuelle()?)
}

/// UNE PAIE D'UN AUTRE MOIS, TELLE QU'UN CALCUL LA LIT (`variables::VariablesDUnePaie::versees`) : la paie ecrite d'un engagement valide,
/// ou une paie reprise d'un ancien logiciel telle que ses pieces la disent (`importe::PaieReprise`), sans rien ranger
/// ni calculer d'elle. Chaque calcul y lit sa grandeur, et une grandeur que les pieces taisent est vide.
#[derive(Debug, Clone)]
pub enum PaieAnterieure {
    Validee(Paie),
    Reprise(crate::importe::PaieReprise),
}

impl PaieAnterieure {
    /// Son brut ; `None` : une paie reprise dont ni les pieces ni la compagnie ne le disent (`PaieVersee::brut_lu`).
    pub fn brut(&self) -> Option<Montant> {
        match self {
            PaieAnterieure::Validee(p) => Some(p.brut),
            PaieAnterieure::Reprise(r) => r.paie.brut_lu(),
        }
    }

    /// La cle de la reprise des cumuls de l'annee (`droit::fiche::RepriseDesCumuls`), que seule une paie reprise donne.
    pub fn reprise_des_cumuls(&self) -> Option<droit::fiche::RepriseDesCumuls> {
        match self {
            PaieAnterieure::Validee(_) => None,
            PaieAnterieure::Reprise(r) => Some(r.paie.reprise_des_cumuls()),
        }
    }
}

/// L'IDENTITE D'UNE PAIE, TELLE QUE LA COMPARE « CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS » (`payee_par`) : son
/// salarie, le numero de contrat qu'elle dit, et la periode qu'elle paie, quand ils sont dits. D'une paie validee d'ici
/// (`d_ici`), la periode que son engagement du mois paie ; d'une piece d'un autre logiciel (`d_une_piece`), la periode
/// et le numero que la piece dit. L'appelant compare des paies du meme mois.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentiteDePaie {
    pub salarie: IdSalarie,
    pub numero: Option<crate::numeros::NumeroContrat>,
    pub periode: Option<PeriodeOuverte>,
}

impl IdentiteDePaie {
    /// LA PAIE D'ICI DE `mois`, LA SEULE SOURCE DE SES DATES : la periode que paie le contrat de son engagement du mois
    /// (`contrat`, celui de la vue du mois, avenants compris : `Engagement::contrat` d'une paie validee, `contrat_du_mois`
    /// d'un engagement), bornee au mois.
    pub fn d_ici(salarie: IdSalarie, numero: Option<crate::numeros::NumeroContrat>, contrat: PeriodeOuverte, mois: Mois) -> IdentiteDePaie {
        IdentiteDePaie { salarie, numero, periode: contrat.croise(&socle::date::Periode::du_mois(mois)).map(PeriodeOuverte::from) }
    }

    /// Une paie validee d'ici (`d_ici`).
    pub fn d_une_paie(p: &Paie) -> IdentiteDePaie {
        IdentiteDePaie::d_ici(p.salarie.id.clone(), p.engagement.numero.clone(), p.engagement.contrat(), p.engagement.mois)
    }

    /// L'engagement valide `o` en `mois` (`d_ici`) ; `None` : il n'est pas valide, ne dit pas son salarie, ne touche pas
    /// le mois de la saisie (`Objet::couvre` : un engagement importe seul ou non actif n'a rien paye ici), ou son contrat
    /// du mois ne se lit pas (`contrat_du_mois`) : il ne compte pas, et son propre calcul le refuse la ou il se regarde.
    pub fn d_un_engagement(o: &Objet, mois: Mois, catalogues: &R<Arc<droit::catalogue::Catalogues>>) -> R<Option<IdentiteDePaie>> {
        let (true, Some(salarie)) = (o.est_valide(), o.carte().salarie.clone()) else { return Ok(None) };
        if socle::echec::de_cote(o.couvre(mois))? != Some(true) {
            return Ok(None);
        }
        Ok(contrat_du_mois(o, mois, catalogues)?.map(|c| IdentiteDePaie::d_ici(salarie, o.carte().numero.clone(), c, mois)))
    }

    /// Une piece d'un autre logiciel : son salarie, le numero et la periode qu'elle dit.
    pub fn d_une_piece(salarie: IdSalarie, numero: Option<crate::numeros::NumeroContrat>, periode: Option<PeriodeOuverte>) -> IdentiteDePaie {
        IdentiteDePaie { salarie, numero, periode }
    }

    /// CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS, LA SEULE REGLE : cette paie (d'une piece) est-elle celle que la paie
    /// validee d'ici `ici` a payee ce mois-la ? Le meme salarie, et leurs periodes se chevauchent : les dates passent
    /// d'abord, meme quand le numero est dit (un contrat repris qui garde ici le numero de l'ancien logiciel : la paie du
    /// 1er au 15 de l'ancien n'est pas celle d'ici du 16 au 31 ; deux pieces justes ne s'effacent pas). Le numero ne sert
    /// que quand la piece ne dit pas ses dates ; une piece qui ne dit ni l'un ni l'autre n'est pas payee ici : une absence
    /// ne devient jamais « paye ». La lisent l'import, qui ne reprend pas une telle paie
    /// (`routes::importation::bulletins`), et ce qui lit les paies reprises, qui ne la compte pas (`LuDUnMois::versees`,
    /// `paies_du_mois_de`) ; les deux le disent par la meme phrase (`phrase_deja_payee_ici`). L'import compare de meme un
    /// bulletin a la paie declaree qu'il complete.
    pub fn payee_par(&self, ici: &IdentiteDePaie) -> bool {
        self.salarie == ici.salarie
            && match (self.periode, ici.periode) {
                (Some(a), Some(b)) => a.fin().is_none_or(|f| f >= b.debut()) && b.fin().is_none_or(|f| f >= a.debut()),
                (Some(_), None) => false,
                (None, _) => self.numero.as_ref().is_some_and(|n| ici.numero.as_ref() == Some(n)),
            }
    }
}

/// LE CONTRAT DE L'ENGAGEMENT `o` EN `mois`, tel que la vue du mois le dit (`Objet::vue`, avenants compris ;
/// `saisie::Carte::contrat`), comme `Engagement::nouveau` le lit. `None` : il ne touche pas le mois, ne dit pas son debut,
/// ou ne se lit pas ; ce qui ne se lit pas se dit la ou son propre calcul le refuse (sa carte, son mois), et ne ferme
/// pas ce qui le lit ici (`socle::echec::de_cote` : seul le disque qui refuse remonte).
pub fn contrat_du_mois(o: &Objet, mois: Mois, catalogues: &R<Arc<droit::catalogue::Catalogues>>) -> R<Option<PeriodeOuverte>> {
    let lu = socle::echec::de_cote(o.vue(mois, catalogues).and_then(|v| v.map(|c| c.contrat()).transpose()))?;
    Ok(lu.flatten().flatten())
}

/// Ce que dit une paie reprise deja payee ici (`IdentiteDePaie::payee_par`), du mois `mois` (dans la graphie `g`), et du
/// salarie `de` quand la phrase le nomme : « janvier 2026 est déjà payé dans ce logiciel », « Janvier 2026 de
/// Champmeslé est déjà payé dans ce logiciel ».
pub fn phrase_deja_payee_ici(mois: Mois, de: Option<&str>, g: Graphie) -> String {
    let de: String = de.map(|d| format!(" de {}", d)).into_iter().collect();
    format!("{}{} est déjà payé dans ce logiciel", mois.libelle(g), de)
}

/// Les numeros des etats d'une validation deja pris (`EnValidation::numero`) : chaque etat en prend un neuf, qu'aucun
/// autre ne reprend.
static ETATS_DE_LA_VALIDATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// UNE VALIDATION EN COURS, EN VALEUR : l'engagement qu'elle valide (sa place) et les paies de ses mois qu'elle vient de
/// calculer, du premier au dernier ; chaque mois lit ceux d'avant (`passe_du_mois`) tels qu'elle les a calcules. Le
/// calcul la recoit de qui le demande, portee par `VariablesDeLaCompagnie` (`validation`, `sous`) : aucune hors d'une
/// validation. Chaque etat a son numero (0 pour aucune), neuf a chaque paie calculee : ce que le geste a lu d'un mois sous
/// un etat ne se sert qu'a lui (`cle_du_mois`).
#[derive(Clone, Default)]
pub struct EnValidation {
    engagement: Option<(stock::PlaceEcrite, Arc<BTreeMap<Mois, R<Arc<PaieEcrite>>>>)>,
    numero: u64,
}

impl EnValidation {
    /// Aucune validation en cours.
    pub fn aucune() -> EnValidation {
        EnValidation::default()
    }

    /// Aucune validation n'est-elle en cours ?
    pub(crate) fn est_aucune(&self) -> bool {
        self.engagement.is_none()
    }

    /// La validation de l'engagement de place `place`, ses mois `paies` deja calcules (ou leur refus), sous un numero neuf.
    fn ouverte(place: stock::PlaceEcrite, paies: BTreeMap<Mois, R<Arc<PaieEcrite>>>) -> EnValidation {
        EnValidation { engagement: Some((place, Arc::new(paies))), numero: ETATS_DE_LA_VALIDATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
    }

    /// La meme, le chapitre `chapitre` de `mois` calcule en plus, sa page ou son refus : un etat neuf.
    fn avec(&self, mois: Mois, chapitre: &crate::paies::Chapitre) -> EnValidation {
        match &self.engagement {
            Some((place, paies)) => {
                let mut paies = (**paies).clone();
                paies.insert(mois, chapitre.page().cloned().map(Arc::new));
                EnValidation::ouverte(*place, paies)
            }
            None => self.clone(),
        }
    }

    /// Une validation est-elle en cours ?
    fn est_ouverte(&self) -> bool {
        self.engagement.is_some()
    }

    /// La place de l'engagement en cours de validation, s'il en est un.
    pub(crate) fn place(&self) -> Option<stock::PlaceEcrite> {
        self.engagement.as_ref().map(|(p, _)| *p)
    }

    /// L'engagement ecrit a `place` est-il celui dont la validation est en cours ?
    pub(crate) fn porte(&self, place: stock::PlaceEcrite) -> bool {
        self.place() == Some(place)
    }
}

/// LES MOIS D'AVANT `mois` DE L'ENGAGEMENT EN SAISIE `o`, comme sa validation les ecrira (`paies_a_valider`) : la page
/// ecrite d'un chapitre que sa modification ne touche pas se garde, les autres se calculent ; le premier qui refuse fait
/// refuser sa carte. Une fois par geste (`LuDuGeste`), quel que soit le lecteur de sa carte.
fn mois_d_avant(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, mois: Mois) -> R<EnValidation> {
    let cle = format!("{:?}|{}|{}", o.place, mois, ctx.du_mois(mois)?.ce_que_prend_un_calcul());
    let geste = disque::forme::une_fois_par_geste(&ctx.racine, || Ok(LuDuGeste::default()))?;
    if let Some(v) = socle::memoire::tenu(&geste.mois_d_avant).get(&cle) {
        return v.clone();
    }
    let v = (|| -> R<EnValidation> {
        let chapitres: Vec<Mois> = o.mois_couverts(mois)?.into_iter().filter(|m| *m < mois).collect();
        let Reprise { precedente, mut gardees, .. } = Reprise::de(ctx, o, || compagnie.pages_ecrites(o))?;
        let touches = chapitres_touches(o, precedente.as_ref().and_then(|p| p.saisie.as_ref()), &chapitres, ChapitresTouches::default(), &ctx.lu.catalogues)?;
        let mut validation = EnValidation::ouverte(o.place, BTreeMap::new());
        for (m, c) in &paies_a_valider(ctx, compagnie, o, &chapitres, &mut gardees, &touches, None, &[])? {
            c.page()?;
            validation = validation.avec(*m, c);
        }
        Ok(validation)
    })();
    let gardee = socle::memoire::tenu(&geste.mois_d_avant).entry(cle).or_insert(v).clone();
    gardee
}

/// UN ENGAGEMENT EN SAISIE SE CALCULE POUR L'ECRAN COMME SA VALIDATION LE CALCULERA, ET POUR LUI SEUL : le calcul de
/// `mois` prend les mois d'avant de chaque engagement de sa saisie commence avant `mois` et encore en saisie
/// (`mois_d_avant`, sous sa propre
/// `EnValidation` : ni un autre engagement en saisie, ni les mois d'avant d'un autre n'y comptent) ; seul le calcul de sa
/// carte les lit (`pour_la_carte`), si bien que l'indemnite de conges montree est celle qui sera retenue. Ce qui n'est pas
/// valide n'existe pas pour un autre engagement : ni le calcul d'une autre carte, ni un autre mois ne le lisent, et ce qui
/// lui manque ne fait refuser que sa carte. Rien ne s'ecrit. Pendant une validation, rien de plus : elle tient deja ses
/// mois. Un engagement valide a la page de chacun de ses chapitres, et rien ne s'y calcule ; ses mois ecrits se lisent
/// tels qu'ils sont (`engagements_valides_du_mois`). Une valeur : pour chacun, sa place, que sa carte
/// porte (`saisie::Carte::place`), et la validation sous laquelle sa carte se calcule, ou le refus du calcul de ses mois
/// d'avant, que seule sa carte rend.
#[derive(Default)]
pub(crate) struct CommeLeurValidation(Vec<(stock::PlaceEcrite, R<EnValidation>)>);

impl CommeLeurValidation {
    /// Aucun engagement de la saisie ne se calcule comme sa validation (une lecture qui ne calcule pas de paie d'ecran).
    pub(crate) fn aucun() -> CommeLeurValidation {
        CommeLeurValidation::default()
    }

    /// Pour la saisie `data` du calcul : seuls ses engagements se calculent, ceux dont une carte de `data` porte la
    /// place (`saisie::Carte::place`), que la saisie soit l'ecran entier ou une partie de ses cartes ; un engagement
    /// que la saisie du calcul ne porte pas n'y compte pour rien, ni un engagement retire, ni un engagement dont tous les
    /// mois sont repris d'un ancien logiciel (`importe_seul`) : ce passe-la ne se rejoue pas. Sous une validation en cours
    /// (celle que `compagnie` porte), aucun.
    pub(crate) fn calculer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois) -> R<CommeLeurValidation> {
        if compagnie.validation().est_ouverte() {
            return Ok(CommeLeurValidation::aucun());
        }
        let mois = data.mois;
        let mut calcules = Vec::new();
        for place in data.engagements.iter().filter_map(|c| c.place) {
            if let Some(o) = compagnie.en_saisie_avant(mois, place)? {
                calcules.push((o.place, mois_d_avant(ctx, compagnie, &o, mois)));
            }
        }
        Ok(CommeLeurValidation(calcules))
    }

    /// CE QUE LE CALCUL DE LA CARTE `carte` LIT, COMME SA VALIDATION LE FERA : `compagnie` sous la validation de son
    /// engagement (celui de sa place portee, `saisie::Carte::place`), dont les mois d'avant se lisent comme ceux d'un
    /// engagement en cours de validation, et eux seuls. `compagnie` telle quelle : une validation est en cours (elle tient
    /// ses mois), ou la carte n'a aucun mois d'avant a calculer (une carte neuve, que rien d'ecrit ne porte, ou un
    /// engagement valide de ce mois). Refus : un de ses mois d'avant ne se calcule pas (sans lui, l'indemnite montree ne
    /// serait pas celle de sa validation) : c'est le refus de sa carte, comme tout ce qui la fait refuser.
    pub(crate) fn pour_la_carte(&self, compagnie: &VariablesDeLaCompagnie, carte: &crate::saisie::Carte) -> R<VariablesDeLaCompagnie> {
        if compagnie.validation().est_ouverte() {
            return Ok(compagnie.clone());
        }
        let Some(place) = carte.place else { return Ok(compagnie.clone()) };
        match self.0.iter().find(|(p, _)| *p == place) {
            Some((_, validation)) => Ok(compagnie.sous(validation.clone()?)),
            None => Ok(compagnie.clone()),
        }
    }
}

/// LES CARTES VALIDES DE `salarie` DANS L'ECRAN DE `mois`, telles que sa saisie les dit, sans rien calculer : un
/// engagement de la validation `validation` (aussi celui dont `CommeLeurValidation::pour_la_carte` calcule la carte comme sa
/// validation) y compte valide, comme son calcul le compte.
pub(crate) fn cartes_validees(lu: &LuDeLaCompagnie, stock: &stock::Stock, mois: Mois, salarie: &IdSalarie, validation: &EnValidation) -> R<Vec<crate::saisie::Carte>> {
    let Some(s) = stock.vue_lue(mois)? else { return Ok(Vec::new()) };
    stock.les_validees_de_se_lisent(lu, mois, Some(salarie))?;
    let mut vue = (*s).clone();
    if let Some(en_cours) = validation.place() {
        for (i, o) in RangDansLeMois::de_chacun(stock.du_mois(mois)?) {
            if en_cours != o.place {
                continue;
            }
            if let Some(c) = i.dans_mut(&mut vue.engagements).filter(|c| c.valide.is_none()) {
                c.valide = Some(crate::saisie::Validee::default());
            }
        }
    }
    Ok(vue.engagements.into_iter().filter(|c| c.valide.is_some() && c.salarie.as_ref() == Some(salarie)).collect())
}

/// LES DEBUTS DES CONTRATS PAYES AU MOIS DU SALARIE `salarie` (la cle de sa fiche) DONT LA PAIE DE `mois` EST ECRITE,
/// lus sur leur carte, sans rien calculer : ce que le compteur de conges lit du mois meme d'une paie quand aucun mois
/// d'avant n'a la paie d'un contrat paye au mois (`conges::compte_sans_la_reprise`). Une paie qui n'est pas ecrite n'y
/// entre pas : la calculer ici referait le calcul qui la demande. `validation` : celle en cours (`EnValidation`).
pub(crate) fn debuts_des_paies_ecrites(lu: &LuDeLaCompagnie, stock: &stock::Stock, mois: Mois, salarie: &IdSalarie, validation: &EnValidation) -> R<Vec<Jour>> {
    let mut debuts = Vec::new();
    for (_, v) in engagements_valides_du_mois(lu, stock, mois, Some(salarie), validation)? {
        let carte = v.objet().carte();
        if carte.mensuelle()? && v.paie_ecrite(&lu.racine, mois)?.is_some() {
            debuts.push(carte.contrat()?.ok_or_else(|| socle::echec::paie_illisible("debut"))?.debut());
        }
    }
    Ok(debuts)
}

/// Les engagements valides de `mois` (de `salarie`, la cle de sa fiche, s'il est dit), avec leur rang a l'ecran, sans
/// rien lire de leur paie : un engagement de la validation `en_cours` y porte les paies qu'elle a deja calculees, et
/// seulement elles (un engagement deja valide, ses paies ecrites a cote). Ce qui est parti n'y change rien (une paie
/// partie se lit comme une paie validee) : le journal des envois ne se lit pas, et un calcul qui lit ces paies ne depend
/// que d'elles (`paies <mois> <salarie>`).
fn engagements_valides_du_mois(lu: &LuDeLaCompagnie, stock: &stock::Stock, mois: Mois, salarie: Option<&IdSalarie>, en_cours: &EnValidation) -> R<Vec<(RangDansLeMois, Valide)>> {
    let mut out = Vec::new();
    stock.les_validees_de_se_lisent(lu, mois, salarie)?;
    for (i, o) in RangDansLeMois::de_chacun(stock.du_mois(mois)?) {
        if salarie.is_some_and(|s| o.carte().salarie.as_ref() != Some(s)) {
            continue;
        }
        let v = match en_cours.engagement.as_ref().filter(|(p, paies)| o.place == *p && (paies.contains_key(&mois) || !o.est_valide())) {
            Some((_, paies)) => {
                let Some(p) = paies.get(&mois) else { continue };
                let mut lue = o.clone();
                let mois_a_completer = lue.mois_a_completer();
                lue.brut_mut().valide = Some(stock::Validation { le: maintenant(), version: None, saisie: None, chapitres_jusqu_a: None, mois_a_completer });
                Valide::de(lue).map(|v| Valide { en_cours: Some((mois, p.clone())), ..v })
            }
            None => Valide::de(o),
        };
        // Seul un engagement qui a une paie ce mois-ci y entre : valide, ou en cours de validation.
        if let Some(v) = v {
            out.push((i, v));
        }
    }
    Ok(out)
}

/// Les numeros des documents de chaque engagement valide de `mois`, au meme rang que `validees_du_mois` : le numero de
/// son bulletin, le premier N CE de son certificat, et le bulletin que sa paie rectifie, tels que la paie ecrite les porte.
/// `garder` : les engagements que lit l'appelant, ceux de `validees_du_mois_parmi` avec le meme `garder`.
pub fn numeros_des_documents(ctx: &Contexte, mois: Mois, departs: &Departs, garder: &dyn Fn(&Valide) -> bool) -> R<Vec<NumerosEcrits>> {
    tels_qu_ecrits(ctx, mois, departs)?
        .iter()
        .filter_map(Etat::valide)
        .filter(|v| garder(v))
        .map(|v| {
            let p = v.paie_ecrite(&ctx.racine, mois)?;
            Ok(NumerosEcrits { bulletin: p.as_ref().and_then(|p| p.bulletin.clone()), premier_ce: p.as_ref().and_then(|p| p.ce), rectifie: p.as_ref().and_then(|p| p.rectifie.clone()) })
        })
        .collect()
}

/// LES BULLETINS DE `mois`, lus sur les pages telles qu'elles sont ecrites, sans rien calculer (`bulletins_du_mois`) :
/// ceux qui sont faits, et les salaries dont un bulletin manque.
#[derive(Debug, Clone, Default)]
pub struct BulletinsDuMois {
    /// Le numero de chaque bulletin fait, rectificatifs compris, dans l'ordre des numeros.
    pub faits: Vec<crate::numeros::NumeroDeBulletin>,
    /// Les salaries dont un bulletin manque : un engagement valide dont la page du mois n'est pas ecrite (ou l'est de son
    /// refus), ou l'est sans numero de bulletin et paie quelque chose (`PaieEcrite::sans_paie`) ; un versement de rappels
    /// valide sans numero de bulletin.
    pub manquent: Vec<IdSalarie>,
}

/// Les bulletins de `mois` (`BulletinsDuMois`) : ce que la DSN du mois porte, et ce qui manque pour qu'elle se fasse.
pub fn bulletins_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs) -> R<BulletinsDuMois> {
    let mut b = BulletinsDuMois::default();
    let mut manque = |c: Option<&IdSalarie>| {
        if let Some(c) = c.filter(|c| !b.manquent.contains(c)) {
            b.manquent.push(c.clone());
        }
    };
    let mut faits = Vec::new();
    for e in tels_qu_ecrits(ctx, mois, departs)? {
        let Some(v) = e.valide() else { continue };
        // Un chapitre refuse n'a pas de bulletin : sa fabrication refusera en le nommant.
        match v.paie_ecrite(&ctx.racine, mois) {
            Ok(Some(p)) => match &p.bulletin {
                Some(n) => faits.push(n.clone()),
                None if p.sans_paie() => {}
                None => manque(v.objet.carte().salarie.as_ref()),
            },
            Ok(None) => manque(v.objet.carte().salarie.as_ref()),
            Err(e) if e.dit_un_manque() => manque(v.objet.carte().salarie.as_ref()),
            Err(e) => return Err(e),
        }
    }
    for (salarie, _, v) in compagnie.versements_du_mois(mois)? {
        match v.valide.as_ref().map(|f| f.bulletin.clone()) {
            Some(Some(n)) => faits.push(n),
            Some(None) => manque(Some(&salarie)),
            None => {}
        }
    }
    faits.sort();
    b.faits = faits;
    Ok(b)
}

/// Ce qu'une paie ecrite porte des documents partis d'elle.
#[derive(Debug, Clone, Default)]
pub struct NumerosEcrits {
    pub bulletin: Option<crate::numeros::NumeroDeBulletin>,
    pub premier_ce: Option<crate::numeros::NumeroDeCertificat>,
    pub rectifie: Option<crate::numeros::NumeroDeBulletin>,
}

// ------------------------------------------------------------------ calculer et ecrire

/// Le rang de l'engagement `o` parmi ceux que `mois` montre.
pub fn rang_dans(ctx: &Contexte, o: &Objet, mois: Mois) -> R<RangDansLeMois> {
    let stock = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    rang_parmi(ctx, &stock, &stock.du_mois(mois)?, o, mois)
}

/// L'engagement `o` tel que le stock le lit maintenant, a l'ecran de `mois` (son rang, `rang_dans`) : un geste qui en
/// revalide plusieurs reprend chacun tel que les precedents l'ont laisse.
fn tel_qu_il_est(ctx: &Contexte, o: &Objet, mois: Mois) -> R<Objet> {
    let stock = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let du_mois = stock.du_mois(mois)?;
    let rang = rang_parmi(ctx, &stock, &du_mois, o, mois)?;
    rang.pris(du_mois).ok_or_else(|| socle::refus!("{} ne touche pas {}", qui_de(ctx, o), mois))
}

/// Le rang de `o` parmi `du_mois`, les engagements du mois qui s'y lisent (`rang_dans`). Refus : `o` ne s'y lit pas (le
/// sien : `stock::CarteRefusee`), ou ne touche pas `mois`.
fn rang_parmi(ctx: &Contexte, stock: &stock::Stock, du_mois: &[Objet], o: &Objet, mois: Mois) -> R<RangDansLeMois> {
    if let Some(r) = RangDansLeMois::du_premier(du_mois, |x| x.place == o.place) {
        return Ok(r);
    }
    match stock.refusees_du_mois(mois)?.into_iter().find(|c| c.objet.place == o.place) {
        Some(c) => Err(c.refus),
        None => Err(socle::refus!("{} ne touche pas {}", qui_de(ctx, o), mois)),
    }
}

/// Le prelevement a la source de la paie `p`, au taux que la DGFiP a transmis et qui vaut le jour de son paiement
/// (`droit::pas::taux_dgfip`), sinon a la grille de l'article 204 H ; `None` pour un mois sans paie. Un bareme sans
/// grille refuse le calcul : un prelevement ne se devine pas (regle 1), et aucun document ne le calcule a la place.
///
/// Un salarie domicilie hors de France n'a pas de prelevement (CGI 204 D) : sa paie retient ce que sa retenue du mois
/// (`droit::pas::retenue_du_mois`) gagne a la compter, apres les paies de son salarie qui la precedent dans le mois
/// (`avant`, dans l'ordre de la saisie, comme `calcul::dfs_deja_deduite`). Le tarif et le seuil de 8 € valent par mois
/// et par salarie (CGI 182 A, III ; 1671 A) : deux paies de 1 000 € retiennent ensemble ce qu'une de 2 000 € retient.
pub(crate) fn prelevement(ctx: &Contexte, p: &Paie, avant: &[Paie]) -> R<Option<droit::pas::Versement>> {
    use droit::fiche::{DomicileFiscal, RetenueALaSource};
    let e = &p.engagement;
    if p.sans_paie() {
        return Ok(None);
    }
    let fin = e.periode_payee()?.fin();
    let bareme = ctx.bareme(&fin.mois_civil().premier_jour())?;
    match p.salarie.champs.domicile_fiscal() {
        DomicileFiscal::EnFrance => {}
        DomicileFiscal::HorsDeFrance(RetenueALaSource::ExclueParUneConvention) => return Ok(Some(droit::pas::non_resident(None))),
        DomicileFiscal::HorsDeFrance(RetenueALaSource::Due) => {
            let mut deja = droit::pas::BaseDeLaRetenue::RIEN;
            for a in avant.iter().filter(|a| a.salarie.id == p.salarie.id && !a.sans_paie()) {
                deja = deja + base_de_la_retenue(a)?;
            }
            let apres = droit::pas::retenue_du_mois(&bareme, deja + base_de_la_retenue(p)?)?;
            let retenue = apres - droit::pas::retenue_du_mois(&bareme, deja)?;
            return Ok(Some(droit::pas::non_resident(Some(retenue))));
        }
    }
    let taux = droit::pas::taux_dgfip(ctx, &p.salarie.id, Some(e.date_du_versement()?), Some(e.mois))?;
    let court = droit::natures::contrat_court(&*e.nat()?, &e.contrat(), fin)?;
    Ok(Some(droit::pas::du_versement(taux.as_ref(), &bareme, assiette_du_pas(p)?, Some(fin), court, droit::pas::ZONE_DEFAUT)?))
}

/// CE QUE LA PAIE `p` APPORTE A LA RETENUE de son salarie domicilie hors de France (`droit::pas::BaseDeLaRetenue`) : la
/// remuneration d'un artiste, son brut moins ses cotisations salariales (CGI 182 A bis ; BOFiP, BOI-IR-DOMIC-10-20-20-20,
/// § 140) ; le salaire d'un autre, ce que le prelevement aurait pris (`assiette_du_pas`, CGI 182 A : le net imposable).
fn base_de_la_retenue(p: &Paie) -> R<droit::pas::BaseDeLaRetenue> {
    let rien = droit::pas::BaseDeLaRetenue::RIEN;
    use droit::fiche::Lue;
    Ok(if *p.salarie.statut.exigee(&p.salarie, droit::fiche::CaseSalarie::Statut)? == droit::fiche::Statut::Artiste {
        droit::pas::BaseDeLaRetenue { artistes: p.brut - p.total_sal, ..rien }
    } else {
        droit::pas::BaseDeLaRetenue { salaires: assiette_du_pas(p)?, ..rien }
    })
}

/// L'ASSIETTE DU PRELEVEMENT A LA SOURCE de la paie `p` : son net imposable, plus l'avance des indemnites journalieres
/// subrogees. « Dans le cas d'une avance faite par un employeur en cas de subrogation des indemnites journalieres : le
/// montant de l'avance s'ajoute a la RNF pour constituer l'assiette du PAS » (S21.G00.50.013,
/// `norme-dsn/texte/bloc-S21.G00.50.txt`) ; cette avance-la, ce que le BOFiP en soumet (`maintien`,
/// `Assiette::IjSubrogeesAssiettePas`). Sans subrogation, aucune avance.
fn assiette_du_pas(p: &Paie) -> R<Montant> {
    let avance = p.bases.get(&droit::assiette::Assiette::IjSubrogeesAssiettePas).map(|b| b.en_euros(droit::assiette::Assiette::IjSubrogeesAssiettePas)).transpose()?;
    // Les rappels de salaire verses avec la paie y sont preleves (`rappel`, BOI-IR-PAS-30-10-50, § 1).
    let net_imposable = p.net_imposable + crate::rappel::RappelCotise::net_imposable_de(&p.rappels);
    Ok(avance.into_iter().fold(net_imposable, |a, m| a + m))
}

/// LE PRELEVEMENT SUR LA PAIE `p` AU TAUX `taux` qu'un bulletin imprime (une paie importee, que ce moteur refait :
/// `ecarts::calculee` ; le taux que le simulateur recoit) : le montant soumis et l'impot preleve, le taux s'appliquant tel
/// quel a l'assiette de la paie (`droit::pas::au_taux_transmis`), comme celui d'une paie validee.
pub fn pas_au_taux_imprime(p: &Paie, taux: droit::pas::TauxDePas) -> R<(Montant, Montant)> {
    Ok(droit::pas::au_taux_transmis(taux, assiette_du_pas(p)?))
}

/// Le prelevement a la source du versement d'une correction, verse avec le mois `mois_du_versement` : la difference de
/// net imposable entre la paie corrigee `apres` et ce qui a ete declare (`net_imposable_declare`).
///
/// BOFiP, BOI-IR-PAS-30-10-50 (`atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-extrait-regularisation.md`) :
/// - § 1 : un rappel de paie « ne donne pas lieu a regularisation, mais doit etre soumis au prelevement a la source et
///   porte dans la declaration souscrite au titre du mois au cours duquel est intervenu le versement du rappel » : la
///   difference qui monte se preleve comme un versement de ce mois-la, datee de sa fin (S21.G00.50.001), au taux DGFiP
///   qui vaut alors, sinon a la grille de l'article 204 H, avec l'abattement d'un contrat court ;
/// - § 90 : un trop-verse qui ne se compense pas (le versement de la correction est negatif) se regularise « au taux de
///   prelevement initialement utilise » : `taux_origine`, le taux du versement declare (S21.G00.56.006), meme l'annee
///   d'apres : « la date butoir » de janvier ne vaut que pour une erreur d'assiette ou de taux (§ 110). Sans lui, pas
///   de prelevement (`None`) : la DSN refuse, le bulletin le dit. Son versement porte un montant soumis nul (fiche
///   1810, `droit::pas::du_versement`).
///
/// Un bareme sans grille refuse, comme pour une paie (regle 1).
pub fn prelevement_de_la_correction(
    ctx: &Contexte, apres: &Paie, net_imposable_declare: Montant, taux_origine: Option<&droit::pas::TauxDePas>, versement: Mois,
) -> R<PrelevementDeLaCorrection> {
    let (debut, fin) = (versement.premier_jour(), versement.dernier_jour());
    // Le net imposable declare comptait les rappels de salaire que la paie versait : la paie corrigee les compte aussi.
    let difference = apres.net_imposable_verse() - net_imposable_declare;
    let e = &apres.engagement;
    let taux = droit::pas::taux_dgfip(ctx, &apres.salarie.id, Some(fin), Some(versement))?;
    let bareme = ctx.bareme(&debut)?;
    let court = droit::natures::contrat_court(&*e.nat()?, &e.contrat(), fin)?;
    let versement = droit::pas::du_versement(taux.as_ref(), &bareme, difference, Some(fin), court, droit::pas::ZONE_DEFAUT)?;
    let prelevement = if difference < Montant::ZERO {
        taux_origine.map(|t| (*t, t.prelevement(difference).au_centime()))
    } else {
        Some((versement.taux, versement.prelevement))
    };
    Ok(PrelevementDeLaCorrection { difference, versement, prelevement })
}

/// Ce que `prelevement_de_la_correction` rend.
pub struct PrelevementDeLaCorrection {
    /// La difference de net imposable (S21.G00.50.002 du versement de la correction).
    pub difference: Montant,
    /// Le taux, son type, son identifiant, le montant soumis et le prelevement du versement (S21.G00.50.006 a .009, .013).
    pub versement: droit::pas::Versement,
    /// Le taux applique et ce que la correction preleve (positif) ou rend (negatif) : celui du versement, ou pour un
    /// trop-verse le taux d'origine (S21.G00.56.006, .007) ; `None` : un trop-verse sans taux d'origine.
    pub prelevement: Option<(droit::pas::TauxDePas, Montant)>,
}

impl PrelevementDeLaCorrection {
    /// Un trop-verse : la difference baisse.
    pub fn indu(&self) -> bool {
        self.difference < Montant::ZERO
    }
}

/// CE QUE LA DSN DIT D'UN TROP-VERSE DONT LE TAUX D'ORIGINE NE SE LIT PAS (`prelevement_de_la_correction`, § 90 : le
/// trop-verse se regularise « au taux de prelevement initialement utilise », qui ne se devine pas) : la DSN qui porte la
/// correction de `mois` pour `qui` refuse avec cette phrase, et ce qui lit l'ecart (`EcartDeclare`) le met de cote avec
/// elle.
pub fn phrase_sans_taux_d_origine(mois: Mois, qui: &str) -> String {
    format!(
        "Correction de {} pour {} : le taux de prélèvement à la source appliqué ce mois-là est introuvable dans le versement déclaré (rubrique S21.G00.50.006). Le bloc 56 de régularisation du PAS doit le citer, et on ne le devine pas. Rien n'est écrit.",
        mois, qui
    )
}

/// L'ECART DE NET ENTRE LA PAIE QUI A ETE VERSEE (`avant`) ET LA PAIE CORRIGEE (`apres`) d'un meme contrat et d'un meme
/// mois, verse -- ou repris -- avec la paie de `mois_versement` : le seul calcul de l'ecart, que lisent le bulletin
/// rectificatif (`documents::bulletin::Rectificatif`, `routes::gestes::depart::ecart_avec_le_bulletin_parti`) et ce
/// qu'un mois verse (`EcartDeclare`, `verses_du_mois`). Les nets sont ceux que les paies versent, rappels de salaire
/// compris (`Paie::net_a_payer_verse`) ; le prelevement de la difference est celui que la DSN qui la porte declare
/// (`prelevement_de_la_correction`, BOFiP, BOI-IR-PAS-30-10-50, § 1 et § 90,
/// `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-extrait-regularisation.md`).
#[derive(Debug, Clone)]
pub struct EcartDeNet {
    pub net_avant: Montant,
    pub net_apres: Montant,
    /// La difference de net imposable (S21.G00.50.002 du versement de la correction).
    pub difference_net_imposable: Montant,
    pub mois_versement: Mois,
    /// Le prelevement de la difference ; `None` : un trop-verse sans taux d'origine, dont le prelevement ne se calcule
    /// pas (la DSN refuse, `phrase_sans_taux_d_origine`).
    pub pas: Option<droit::pas::Versement>,
}

impl EcartDeNet {
    /// L'ecart entre `avant` et `apres`, verse avec `mois_versement` ; un trop-verse se reprend au taux initialement utilise
    /// (`taux_initial`, `taux_de_pas_initial`).
    pub fn entre(ctx: &Contexte, avant: &Paie, apres: &Paie, taux_initial: Option<droit::pas::TauxDePas>, mois_versement: Mois) -> R<EcartDeNet> {
        let pc = prelevement_de_la_correction(ctx, apres, avant.net_imposable_verse(), taux_initial.as_ref(), mois_versement)?;
        let pas = pc.prelevement.map(|(taux, prelevement)| droit::pas::Versement { taux, prelevement, ..pc.versement.clone() });
        Ok(EcartDeNet { net_avant: avant.net_a_payer_verse(), net_apres: apres.net_a_payer_verse(), difference_net_imposable: pc.difference, mois_versement, pas })
    }

    /// La difference de net a payer.
    pub fn difference_net(&self) -> Montant {
        self.net_apres - self.net_avant
    }

    /// Le prelevement reprend-il un trop-verse (au taux du mois de l'indu) ? La difference de net imposable baisse.
    pub fn reprend_un_indu(&self) -> bool {
        self.difference_net_imposable < Montant::ZERO
    }

    /// CE QUE L'ECART VERSE AU SALARIE : la difference de net, moins l'impot que la difference retient ; negatif, un
    /// trop-verse a recuperer sur le salarie. `None` : le prelevement ne se calcule pas (`pas`).
    pub fn a_verser(&self) -> Option<Montant> {
        self.pas.as_ref().map(|v| self.difference_net() - v.impot_retenu())
    }
}

/// La paie de l'engagement `o` pour `mois`, calculee maintenant : `{"paie", "fiches", "pas"}`.
pub(crate) fn calculer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, mois: Mois) -> R<PaieEcrite> {
    let i = rang_dans(ctx, o, mois)?;
    calculer_les_rangs(ctx, compagnie, mois, &[i])?.pop().ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"))
}

/// UNE PAIE VALIDEE GARDE CE QU'ELLE A PAYE D'INDEMNITE KILOMETRIQUE (`crate::kilometres_au_bareme`) : le calcul qui la
/// refait lit les lignes de sa paie ecrite du mois. Pose, sur chaque carte validee de `cartes` que `garder` retient, les
/// lignes de la paie ecrite de `mois` de son engagement (`saisie::Validee::paie_ecrite`) : l'objet de `objets` (ceux du
/// mois, `Stock::du_mois`) qui a son salarie et son numero de contrat, la cle de ce qui est parti. La validation
/// (`calculer_les_rangs`) et l'ecran (`avec_les_paies_ecrites`) la lisent par ce seul chemin. Une carte validee porte
/// toujours son numero, et son engagement est parmi les objets du mois : l'un ou l'autre qui manque se refuse. Celle dont
/// l'engagement n'a pas encore de paie ecrite du mois n'en a pas : son taux se lit du bareme.
pub(crate) fn poser_les_paies_ecrites(racine: &Path, mois: Mois, objets: &[Objet], cartes: &mut [Carte], garder: impl Fn(&Carte) -> bool) -> R<()> {
    for e in cartes.iter_mut() {
        if e.valide.is_none() || !garder(e) {
            continue;
        }
        let numero = e.numero.clone().ok_or_else(|| socle::fichiers::absent("numéro d'un engagement validé"))?;
        let o = objets
            .iter()
            .find(|o| o.carte().salarie == e.salarie && o.carte().numero.as_ref() == Some(&numero))
            .ok_or_else(|| socle::refus!("{} : l'engagement validé {} n'est pas parmi ceux du mois.", mois, numero))?;
        let paie = crate::paies::chapitre(racine, o, mois)?.and_then(|c| c.ecrite().map(|p| p.paie.engagement.lignes.clone()));
        if let Some(v) = e.valide.as_mut() {
            v.paie_ecrite = paie;
        }
    }
    Ok(())
}

/// La saisie `data` telle que l'ecran la calcule : chaque carte validee avec les lignes de sa paie ecrite du mois, comme
/// sa validation la refait (`poser_les_paies_ecrites`). La vue du mois (`Stock::vue_du_mois`) ne les porte pas.
#[cfg(feature = "saisie")]
pub(crate) fn avec_les_paies_ecrites(lu: &droit::contexte::LuDeLaCompagnie, data: &crate::saisie::VueDuMois) -> R<crate::saisie::VueDuMois> {
    let mut data = data.clone();
    if data.engagements.iter().any(|e| e.valide.is_some()) {
        let objets = crate::stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?.du_mois(data.mois)?;
        poser_les_paies_ecrites(&lu.racine, data.mois, &objets, &mut data.engagements, |_| true)?;
    }
    Ok(data)
}

/// Ce que la saisie `data` d'un mois pose pour tous ses engagements (comme `stock::empreinte_de_saisie` la separe).
fn mois_lu(data: &crate::saisie::VueDuMois) -> crate::saisie::CeQueLeMoisDit {
    crate::saisie::CeQueLeMoisDit { taux_cachet: data.taux_cachet.clone() }
}

/// Les paies des engagements de rangs `rangs` dans l'ecran de `mois`, d'un seul calcul du mois, au contexte du mois :
/// chacune `{"paie", "fiches", "saisie_du_mois", "pas"}`, dans l'ordre de `rangs`.
///
/// UNE PAIE ECRITE NE LIT QUE DES ENGAGEMENTS VALIDES : le calcul se fait sur les engagements valides du mois et ceux
/// de `rangs`, comptes comme valides ; un engagement en saisie n'entre pas dans le calcul d'une paie ecrite. DES AUTRES ENGAGEMENTS DU MOIS, ELLE NE LIT QUE CEUX
/// DE SON SALARIE : le calcul ne prend qu'eux, et ce qui refuse la paie d'un salarie n'empeche pas celle d'un autre.
fn calculer_les_rangs(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, rangs: &[RangDansLeMois]) -> R<Vec<PaieEcrite>> {
    let _posee = socle::pile::question("les paies d'un mois", format!("{} {:?} {:?}", mois, rangs, compagnie.validation().place()))?;
    let ctx = &ctx.du_mois(mois)?;
    let (data, places, objets) = saisie_des_rangs(&ctx.lu, &*stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?, mois, rangs)?;
    let s = crate::charger_donnees(ctx, compagnie, &data, crate::LectureDesCartes::Saisie, &[])?;
    let mois_lu = mois_lu(&data);
    rangs
        .iter()
        .map(|i| {
            let j = *places.get(i).ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"))?;
            let mut p = s.paies.get(j).cloned().ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"))?;
            let o = i.dans(&objets).ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"))?;
            let carte = data.engagements.get(j).ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"))?;
            p.ecrire().rappels = rappels_verses(ctx, compagnie, o, mois, carte)?;
            let pas = prelevement(ctx, &p, &s.paies[..j])?;
            let trop = crate::trop_percu::au_dela(ctx, &p, pas.as_ref())?;
            p.ecrire().avertissements.extend(trop);
            let p = &p;
            let (conges, conges_avant) = crate::conges::compteur_ecrit(ctx, compagnie, p, mois)?.unzip();
            let garanties = crate::calcul::garanties_collectives(&*crate::calcul::pile_de_la_paie(ctx, p)?);
            let annee = crate::annee::ApportALAnnee::de_la_paie(p, contrat_intermittent(o)?, &ctx.lu.regles()?, Some(&garanties))?;
            Ok(PaieEcrite {
                paie: relire::ecrire(p)?,
                fiches: relire::FichesDuCalcul::de(p)?,
                saisie_du_mois: mois_lu.clone(),
                empreinte: std::marker::PhantomData,
                pas,
                conges,
                conges_avant,
                annee: Some(annee),
                bulletin: None,
                ce: None,
                rectifie: None,
                recalcul: std::marker::PhantomData,
            })
        })
        .collect()
}

/// LES RAPPELS DE SALAIRE QUE LA CARTE `carte` DE L'ENGAGEMENT `o` VERSE EN `mois` (`ligne::RappelDeSalaire`), chacun
/// cotise au contexte du mois `r` qu'il corrige (`rappel::RappelCotise`) : la paie de `r` calculee avec les rappels de
/// `r` verses avant `mois` et ceux de cette carte, moins la meme sans ceux de cette carte (`paie_rappelee`). Les deux se
/// calculent ici, au meme moment : un bareme, une fiche ou un taux AT/MP changes depuis la paie de `r` n'entrent pas
/// dans le rappel. Un rappel qui ne se calcule pas refuse en se nommant.
pub(crate) fn rappels_verses(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, o: &Objet, mois: Mois, carte: &crate::saisie::Carte) -> R<Vec<crate::rappel::RappelCotise>> {
    let salarie = o.carte().salarie.clone().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    rappels_des_lignes(ctx, compagnie, Some(o), &salarie, mois, carte.lignes())
}

/// LES RAPPELS DE SALAIRE QUE LES LIGNES `lignes` VERSENT EN `mois` AU SALARIE `salarie`, LE SEUL CHEMIN DE LEUR CALCUL,
/// quel que soit ce qui les porte : la paie de M de l'engagement `porteur` (`rappels_verses`), ou le versement de
/// rappels d'un contrat fini (`porteur` absent, `calculer_le_versement`). Chaque rappel corrige le mois `r` du contrat
/// qu'il vise (`ligne::MoisRappele::contrat_vise` : celui qu'il nomme, sinon celui du porteur) et se cotise au contexte
/// de `r` : la paie de `r` de ce contrat calculee avec les rappels de `r` verses avant `mois` (`rappels_verses_avant`) et
/// ceux de ces lignes, moins la meme sans ceux de ces lignes (`paie_rappelee`).
pub(crate) fn rappels_des_lignes(
    ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, porteur: Option<&Objet>, salarie: &IdSalarie, mois: Mois, lignes: &[crate::LignePaie],
) -> R<Vec<crate::rappel::RappelCotise>> {
    let du_porteur = porteur.and_then(|o| o.carte().numero.clone());
    let mut par: BTreeMap<(Option<crate::numeros::NumeroContrat>, Mois), Vec<crate::LignePaie>> = BTreeMap::new();
    for l in lignes {
        if let Some(crate::ligne::RappelDeSalaire { mois_rappele: Some(m), .. }) = l.rappel() {
            if m.mois < mois {
                let autre = m.contrat.clone().filter(|c| Some(c) != du_porteur.as_ref());
                par.entry((autre, m.mois)).or_default().push(l.clone());
            }
        }
    }
    let mut out = Vec::new();
    for ((contrat, r), de_ces_lignes) in par {
        let nomme = |e: Echec| {
            socle::refus!(
                "{} : le rappel de salaire {} pour {} ne se calcule pas : {}",
                ctx.nomme(salarie),
                socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)),
                r.libelle(socle::mois::Graphie::Accentuee),
                e
            )
        };
        let o = match (&contrat, porteur) {
            (None, Some(o)) => o.clone(),
            (None, None) => return Err(nomme(socle::refus!("le rappel ne dit pas son contrat"))),
            (Some(n), _) => compagnie.du_contrat(salarie, n)?
                .ok_or_else(|| nomme(socle::refus!("le contrat n° {} n'est pas un contrat du salarié", n)))?,
        };
        let ctx_r = ctx.du_mois(r).map_err(nomme)?;
        let avant = compagnie.rappels_verses_avant(&o, porteur.is_some_and(|p| p.place == o.place), r, mois)?;
        let sans = paie_rappelee(&ctx_r, compagnie, &o, r, avant.clone()).map_err(nomme)?;
        let avec = paie_rappelee(&ctx_r, compagnie, &o, r, avant.into_iter().chain(de_ces_lignes.iter().cloned()).collect()).map_err(nomme)?;
        let remuneration = de_ces_lignes.iter().map(|l| crate::calcul::ligne_brut(l, &ctx_r)).collect::<R<Vec<_>>>().map_err(nomme)?;
        out.push(crate::rappel::RappelCotise::de(r, contrat, remuneration, &avec, &sans)?);
    }
    Ok(out)
}

/// LES RAPPELS DE SALAIRE DU MOIS `r` DU CONTRAT `o` VERSES ENTRE `r` ET `verse` (exclus), d'ou qu'ils soient portes :
/// les cartes de ce contrat (`Objet::rappels_verses_avant`), ses versements de rappels (`paies::versement`), et les
/// cartes des autres engagements du salarie qui le nomment (`ligne::MoisRappele::contrat`), dans l'ordre des mois.
///
/// CE QUI N'EST PAS VALIDE N'EXISTE PAS (AGENTS.md) : seuls comptent les rappels d'un engagement valide et d'un versement
/// valide. Les cartes de `o` lui-meme comptent aussi quand il est le porteur (`porteur`) : elles se valident avec la carte
/// qui verse le rappel qu'on calcule.
pub(crate) fn rappels_verses_avant(lu: &droit::contexte::LuDeLaCompagnie, o: &Objet, porteur: bool, r: Mois, verse: Mois) -> R<Vec<crate::LignePaie>> {
    let mut out = match porteur || o.est_valide() {
        true => o.rappels_verses_avant(r, verse)?,
        false => Vec::new(),
    };
    let Some(numero) = o.carte().numero.clone() else { return Ok(out) };
    let salarie = o.carte().salarie.clone();
    let stock = crate::stock::Stock::du_dossier(&lu.racine, &lu.catalogues)?;
    let mut m = r.suivant();
    while m < verse {
        if let Some(v) = crate::paies::versement(&lu.racine, o, m)?.filter(|v| v.valide.is_some()) {
            out.extend(v.lignes.iter().filter(|l| o.rappelle(l, r) || nomme(l, &numero, r)).cloned());
        }
        if let Some(s) = &salarie {
            stock.les_validees_de_se_lisent(lu, m, Some(s))?;
        }
        for autre in stock.du_mois(m)? {
            if autre.place == o.place || autre.carte().salarie != salarie || !autre.est_valide() {
                continue;
            }
            if let Some(carte) = autre.vue(m, &lu.catalogues)? {
                out.extend(carte.lignes().iter().filter(|l| nomme(l, &numero, r)).cloned());
            }
        }
        m = m.suivant();
    }
    Ok(out)
}

/// La ligne `l` est-elle un rappel du mois `r` qui nomme le contrat `numero` ?
fn nomme(l: &crate::LignePaie, numero: &crate::numeros::NumeroContrat, r: Mois) -> bool {
    l.rappel().and_then(|x| x.mois_rappele.as_ref()).is_some_and(|m| m.mois == r && m.contrat.as_ref() == Some(numero))
}

// ------------------------------------------------------------------ le versement de rappels d'un contrat fini

/// LE CONTRAT FINI `numero` DU SALARIE `salarie` QUE VERSENT EN `mois` DES RAPPELS (`rappel::Versement`) : son engagement
/// valide, dont la derniere paie precede `mois`. Refus, en le disant : un contrat que le salarie n'a pas, qui n'est pas
/// valide, ou qui paie encore en `mois` ou apres (ses rappels vont alors sur sa carte de ce mois). `trouve` : l'engagement
/// que porte le contrat (`Stock::du_contrat`), ou le refus de sa recherche.
fn contrat_fini(ctx: &Contexte, trouve: R<Option<Objet>>, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<Objet> {
    Ok(contrat_fini_valide(ctx, trouve, salarie, numero, mois)?.objet)
}

/// `contrat_fini`, en engagement valide (`Valide`) : le type porte la validation.
fn contrat_fini_valide(ctx: &Contexte, trouve: R<Option<Objet>>, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<Valide> {
    let Some(v) = trouve?.and_then(Valide::de) else {
        let stock = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let abime = stock.abimes().find(|(_, a)| a.salarie().as_ref() == Some(salarie) && a.numeros().contains(numero)).map(|(m, a)| a.refus(m));
        return Err(match abime {
            Some(e) => e,
            None => socle::refus!("{} : le contrat n° {} n'est pas un contrat validé du salarié. Rien n'est écrit.", ctx.nomme(salarie), numero),
        });
    };
    if v.objet.dernier_mois()?.is_none_or(|d| d >= mois) {
        return Err(socle::refus!(
            "{} : le contrat n° {} n'est pas fini avant {} ; ses rappels de salaire se versent sur sa carte de ce mois. Rien n'est écrit.",
            qui_de(ctx, &v.objet),
            numero,
            mois.libelle(Graphie::Accentuee)
        ));
    }
    Ok(v)
}

/// LA DERNIERE PAIE DU CONTRAT FINI `o` AVANT `mois`, telle qu'elle a ete validee : la base de la paie de son versement de
/// rappels (`rappel::VersementDeRappels::en_paie`). Elle se prend au passe de son mois (`passe_du_mois`), relue une fois
/// par geste (`LuDUnMois::relue_de`).
fn derniere_paie(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, o: &Objet, mois: Mois) -> R<Paie> {
    let pas_valide = || socle::refus!("{} : le contrat n'est pas validé.", qui_de(ctx, o));
    let salarie = o.carte().salarie.clone().filter(|_| o.est_valide()).ok_or_else(pas_valide)?;
    let m = crate::paies::presentes(&ctx.racine, o)?
        .into_keys()
        .filter(|m| *m < mois)
        .max()
        .ok_or_else(|| socle::refus!("{} : le contrat n'a aucune paie validée avant {}.", qui_de(ctx, o), mois.libelle(Graphie::Accentuee)))?;
    let passe = passe_du_mois(ctx, compagnie, m, &salarie)?;
    lu_du_mois(ctx, compagnie, m, &salarie)?.relue_de(&passe, o)?.ok_or_else(pas_valide)
}

/// LE JOUR DU VERSEMENT DE RAPPELS D'UN CONTRAT FINI (S21.G00.50.001, la « date de paiement » du bulletin) : celui que la
/// carte dit (`dit`), sinon celui que la compagnie a choisi pour cette nature de contrat
/// (`droit::versement::Versement::de_la_fiche`), dans le mois `mois` du versement. Une compagnie qui paie « à la fin du
/// contrat » n'a pas de jour pour un contrat deja fini : seule elle le connait, le calcul refuse en nommant la case.
fn jour_du_versement_de_rappels(ctx: &Contexte, contrat: &Paie, mois: Mois, dit: Option<Jour>) -> R<Jour> {
    if let Some(d) = dit {
        return Ok(d);
    }
    match droit::versement::Versement::de_la_fiche(&ctx.entreprise_au(&mois.dernier_jour()), &*contrat.engagement.nat()?)? {
        droit::versement::Versement::FinDuContrat => Err(socle::echec::cle(
            socle::mots!(
                "{} : la compagnie verse les salaires à la fin du contrat, et ce contrat est fini : dire le jour du versement \
                 des rappels de salaire, case « Date de paiement » de la carte.",
                ctx.nomme(&contrat.salarie.id)
            ),
            "date_paiement",
        )),
        v => v.jour(mois, mois.dernier_jour()),
    }
}

/// LE VERSEMENT DE RAPPELS `v` DU CONTRAT FINI `o`, VERSE EN `mois`, CALCULE : ses rappels par le seul chemin de leur
/// calcul (`rappels_des_lignes`, sans porteur : chaque ligne nomme le contrat), son jour, et son prelevement a la source,
/// au titre du mois du versement (BOI-IR-PAS-30-10-50, § 1 : un rappel « doit etre soumis au prelevement a la source et
/// porte dans la declaration souscrite au titre du mois au cours duquel est intervenu le versement du rappel »), au taux
/// DGFiP qui vaut le jour du versement, sinon a la grille de l'article 204 H, comme une paie (`prelevement`).
fn calculer_le_versement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, mois: Mois, v: &crate::rappel::Versement) -> R<crate::rappel::VersementDeRappels> {
    let salarie = o.carte().salarie.clone().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    let contrat = derniere_paie(ctx, compagnie, o, mois)?;
    // Une ligne de rappel dont le mois n'est pas dit ne se calcule pas : la carte se complete.
    if v.lignes.iter().any(|l| l.rappel().is_some_and(|r| r.mois_rappele.is_none())) {
        return Err(socle::echec::cle(
            socle::mots!("{} : dire le mois que rappelle chaque rappel de salaire, case « Mois rappelé ».", ctx.nomme(&salarie)),
            "lignes",
        ));
    }
    let rappels = rappels_des_lignes(ctx, compagnie, None, &salarie, mois, &v.lignes)?;
    let date = jour_du_versement_de_rappels(ctx, &contrat, mois, v.date_paiement)?;
    let e = &contrat.engagement;
    let taux = droit::pas::taux_dgfip(ctx, &salarie, Some(date), Some(mois))?;
    let bareme = ctx.bareme(&mois.premier_jour())?;
    let court = droit::natures::contrat_court(&*e.nat()?, &e.contrat(), e.periode_payee()?.fin())?;
    let net_imposable = crate::rappel::RappelCotise::net_imposable_de(&rappels);
    let pas = droit::pas::du_versement(taux.as_ref(), &bareme, net_imposable, Some(mois.dernier_jour()), court, droit::pas::ZONE_DEFAUT)?;
    Ok(crate::rappel::VersementDeRappels { rappels, date_du_versement: date, pas, bulletin: None, le: maintenant() })
}

/// LA CARTE DE `mois` EST-ELLE UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI, et duquel ? Oui quand toutes ses lignes sont des
/// rappels de salaire, qu'au moins un nomme un contrat fini avant `mois` de son salarie
/// (`ligne::MoisRappele::contrat`), et qu'aucun n'en nomme un autre ; un rappel dont le mois n'est pas encore dit y reste.
/// Sinon, la carte est celle d'un engagement (`None`). Le choix ne demande rien a la personne : la carte qu'elle remplit
/// est une carte comme une autre (Leandre, 03/12/2026 : « il y a rien de visible, c'est juste un rappel »).
pub fn versement_de_la_carte(ctx: &Contexte, mois: Mois, carte: &crate::saisie::Carte) -> R<Option<crate::numeros::NumeroContrat>> {
    let Some(salarie) = &carte.salarie else { return Ok(None) };
    let lignes = carte.lignes();
    if lignes.is_empty() || lignes.iter().any(|l| l.rappel().is_none()) {
        return Ok(None);
    }
    let mut nommes: Vec<&crate::numeros::NumeroContrat> = Vec::new();
    for n in lignes.iter().filter_map(|l| l.rappel()?.mois_rappele.as_ref()?.contrat.as_ref()) {
        if !nommes.contains(&n) {
            nommes.push(n);
        }
    }
    let [n] = nommes[..] else { return Ok(None) };
    let fini = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, n)?.filter(Objet::est_valide).map(|o| o.dernier_mois()).transpose()?.flatten().is_some_and(|d| d < mois);
    Ok(fini.then(|| n.clone()))
}

/// LA CARTE `carte` DE `mois`, SES RAPPELS DE SALAIRE VISANT LEUR CONTRAT : un rappel dont le mois rappele ne dit pas de
/// contrat vise celui de la carte (`ligne::MoisRappele::contrat_vise`) ; quand le contrat de la carte (`de_la_carte`,
/// aucun pour une carte neuve) n'a pas ete paye ce mois-la et qu'un seul contrat du salarie l'a ete
/// (`paies::mois_rappelables_du_salarie`), le rappel nomme ce contrat. Sinon la ligne reste telle qu'elle est.
pub fn avec_les_contrats_vises(ctx: &Contexte, mois: Mois, carte: &crate::saisie::Carte, de_la_carte: Option<&Objet>) -> R<crate::saisie::Carte> {
    let (Some(salarie), Some(lignes)) = (&carte.salarie, &carte.lignes) else { return Ok(carte.clone()) };
    if !lignes.iter().any(|l| l.rappel().is_some_and(|r| r.mois_rappele.as_ref().is_some_and(|m| m.contrat.is_none()))) {
        return Ok(carte.clone());
    }
    let rappelables = crate::paies::mois_rappelables_du_salarie(&ctx.lu, salarie, de_la_carte, mois)?;
    let mut lignes = lignes.clone();
    for l in lignes.iter_mut() {
        let crate::LignePaie::Rappel(r) = l else { continue };
        let Some(m) = r.mois_rappele.as_mut().filter(|m| m.contrat.is_none()) else { continue };
        let du_mois: Vec<&crate::ligne::MoisRappele> = rappelables.iter().map(|(x, _)| x).filter(|x| x.mois == m.mois).collect();
        if let [seul] = du_mois[..] {
            m.contrat = seul.contrat.clone();
        }
    }
    Ok(crate::saisie::Carte { lignes: Some(lignes), ..carte.clone() })
}

/// LE VERSEMENT DE RAPPELS DE `mois` DU CONTRAT FINI `numero` DE `salarie` S'ECRIT EN SAISIE : `lignes`, toutes des
/// rappels de salaire, chacun d'un mois de ce contrat qui le nomme (`ligne::MoisRappele::contrat`) ou dont le mois n'est
/// pas encore dit, et le jour que la carte dit (`date_paiement`). Le contrat ne se rouvre pas : sa paie rappelee reste
/// validee et intouchee (Leandre, 03/12/2026) ; seule l'entree du contrat au fichier des paies de `mois` change
/// (`paies::Entree::versement`). Aucune ligne efface un versement que rien n'a declare. Refus, sans rien ecrire : un
/// contrat qui n'est pas fini avant `mois`, une ligne qui n'est pas un rappel de ce contrat, un versement deja valide (il
/// se modifie d'abord, `modifier_le_versement`), un versement declare qu'on viderait (son montant se met a zero), un mois
/// rappele deux fois dans `mois` (`paies::refuser_un_mois_rappele_deux_fois`).
pub fn ecrire_le_versement(
    ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois, lignes: Vec<crate::LignePaie>, date_paiement: Option<Jour>,
) -> R<()> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let avant = crate::paies::versement(&ctx.racine, &o, mois)?;
    if avant.as_ref().map(|v| (&v.lignes, v.date_paiement)) == Some((&lignes, date_paiement)) {
        return Ok(());
    }
    if avant.as_ref().is_some_and(|v| v.valide.is_some()) {
        return Err(socle::refus!(
            "{} : le versement des rappels de salaire {} est validé, il se modifie d'un geste. Rien n'est écrit.",
            qui_de(ctx, &o),
            socle::texte::de(&mois.libelle(Graphie::Accentuee))
        ));
    }
    let deja: &[crate::LignePaie] = match &avant {
        Some(v) => &v.lignes,
        None => &[],
    };
    crate::paies::refuser_un_mois_rappele_deux_fois(&ctx.lu, Some(salarie), Some(numero), mois, &lignes, deja, crate::paies::PorteurDeRappels::Versement(numero))?;
    for l in &lignes {
        let du_contrat = l.rappel().is_some_and(|r| r.mois_rappele.as_ref().is_none_or(|m| m.mois < mois && m.contrat.as_ref() == Some(numero)));
        if !du_contrat {
            return Err(socle::refus!(
                "{} : le contrat est fini ; sa carte {} ne porte que des rappels de salaire d'un mois de ce contrat. Rien n'est écrit.",
                qui_de(ctx, &o),
                socle::texte::de(&mois.libelle(Graphie::Accentuee))
            ));
        }
    }
    // Un versement neuf n'a rien de declare.
    let declares: Vec<_> = avant.into_iter().flat_map(|v| v.declares).collect();
    let neuf = if lignes.is_empty() {
        if !declares.is_empty() {
            return Err(socle::refus!(
                "{} : le versement des rappels de salaire {} est déclaré ; il ne se vide pas, son montant se met à 0. Rien n'est écrit.",
                qui_de(ctx, &o),
                socle::texte::de(&mois.libelle(Graphie::Accentuee))
            ));
        }
        None
    } else {
        Some(crate::rappel::Versement { lignes, date_paiement, valide: None, declares, brouillon: None })
    };
    crate::paies::poser_le_versement(&ctx.racine, &o, mois, neuf)
}

/// LE VERSEMENT DE RAPPELS DE `mois` DU CONTRAT FINI `numero` DE `salarie` SE VALIDE AVEC SON MOIS : il se calcule
/// (`calculer_le_versement`) et s'ecrit dans son entree, et dans elle seule. Valider ce qui l'est deja ne change rien.
/// Refus : aucun versement en saisie ce mois, ou un rappel qui ne se calcule pas, en le nommant.
pub fn valider_le_versement(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<crate::rappel::VersementDeRappels> {
    let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let mut v = crate::paies::versement(&ctx.racine, &o, mois)?.ok_or_else(|| {
        socle::refus!("{} : aucun rappel de salaire n'est versé en {}.", qui_de(ctx, &o), mois.libelle(Graphie::Accentuee))
    })?;
    if let Some(fait) = &v.valide {
        return Ok(fait.clone());
    }
    let fait = calculer_le_versement(ctx, compagnie, &o, mois, &v)?;
    v.valide = Some(fait.clone());
    crate::paies::poser_le_versement(&ctx.racine, &o, mois, Some(v))?;
    Ok(fait)
}

/// LE VERSEMENT DE RAPPELS DE `mois` DU CONTRAT FINI `numero` DE `salarie` REPASSE EN SAISIE : son entree perd ce que sa
/// validation avait ecrit ; ce qu'une DSN en a emporte (`rappel::Versement::declare_par`, `departs`) reste dans ce qui
/// est declare (`rappel::Versement::declares`), comme une paie garde la version sur laquelle sa DSN est partie : la
/// correction l'annulera. Le contrat, lui, ne bouge pas.
pub fn modifier_le_versement(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois, departs: &Departs) -> R<()> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let Some(mut v) = crate::paies::versement(&ctx.racine, &o, mois)? else { return Ok(()) };
    let Some(fait) = v.valide.take() else { return Ok(()) };
    // Son brouillon est la carte qu'il prend : il s'en va.
    v.brouillon = None;
    let deja = v.declares.last().is_some_and(|d| d.memes_chiffres(&fait));
    if !deja && crate::rappel::Versement::declare_par(&fait, departs, salarie, numero, mois, None) {
        v.declares.push(fait);
    }
    crate::paies::poser_le_versement(&ctx.racine, &o, mois, Some(v))
}

/// LE BROUILLON DU VERSEMENT VALIDE DE `mois` DU CONTRAT FINI `numero` DE `salarie` (`rappel::Versement::brouillon`)
/// devient `brouillon` (`None` : il s'efface) ; rien d'autre ne change. Refus : un versement en saisie (sa carte s'ecrit
/// telle qu'elle est, `ecrire_le_versement`).
pub fn poser_le_brouillon_du_versement(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois, brouillon: Option<stock::CarteEnBrouillon>) -> R<()> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let Some(mut v) = crate::paies::versement(&ctx.racine, &o, mois)?.filter(|v| v.valide.is_some()) else {
        return Err(socle::refus!("{} : le versement des rappels de salaire {} n'est pas validé ; sa carte s'écrit telle qu'elle est. Rien n'est écrit.", qui_de(ctx, &o), socle::texte::de(&mois.libelle(Graphie::Accentuee))));
    };
    if v.brouillon == brouillon {
        return Ok(());
    }
    v.brouillon = brouillon;
    crate::paies::poser_le_versement(&ctx.racine, &o, mois, Some(v))
}

/// LE VERSEMENT DE `mois` DU CONTRAT FINI `numero` DE `salarie` EST-IL DECLARE dans son etat valide present ? Ce que la
/// modification d'un versement avertit (`routes::engagement`), comme celle d'une paie partie.
pub fn versement_declare(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois, departs: &Departs) -> R<bool> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    Ok(crate::paies::versement(&ctx.racine, &o, mois)?.and_then(|v| v.valide).is_some_and(|f| crate::rappel::Versement::declare_par(&f, departs, salarie, numero, mois, None)))
}

/// UNE CARTE DE L'ECRAN DE `mois` QUI VERSE DES RAPPELS D'UN CONTRAT FINI (`rappel::Versement`) : son salarie, son contrat,
/// la carte que l'ecran montre (son salarie, les dates et le numero du contrat, ses lignes, son jour de paiement, valide ou
/// non) et le versement ecrit. Son adresse est celle de son contrat, de sorte versement (`stock::AdresseDeLaCarte::du_versement`).
#[derive(Debug, Clone)]
pub struct CarteDeVersement {
    pub salarie: IdSalarie,
    pub numero: crate::numeros::NumeroContrat,
    pub carte: crate::saisie::Carte,
    pub versement: crate::rappel::Versement,
}

impl CarteDeVersement {
    /// Le versement valide, en paie de son mois (`rappel::VersementDeRappels::en_paie`) ; `None` : en saisie.
    pub fn paie(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<Option<Paie>> {
        let Some(fait) = &self.versement.valide else { return Ok(None) };
        let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&self.salarie, &self.numero), &self.salarie, &self.numero, mois)?;
        Ok(Some(fait.en_paie(&derniere_paie(ctx, compagnie, &o, mois)?, mois)))
    }

    /// Le versement tel que la carte `carte` le dit, calcule sans rien ecrire, en paie de son mois : ce que l'ecran montre
    /// d'un versement en saisie. Refus : ce qui manque a son calcul, en le nommant.
    pub fn paie_calculee(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, carte: &crate::saisie::Carte) -> R<Paie> {
        let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&self.salarie, &self.numero), &self.salarie, &self.numero, mois)?;
        let v = crate::rappel::Versement { lignes: carte.lignes().to_vec(), date_paiement: carte.date_paiement, valide: None, declares: Vec::new(), brouillon: None };
        let fait = calculer_le_versement(ctx, compagnie, &o, mois, &v)?;
        Ok(fait.en_paie(&derniere_paie(ctx, compagnie, &o, mois)?, mois))
    }
}

impl CarteDeVersement {
    /// La carte du versement `v` de `mois` du contrat fini `o` (le numero `numero` de `salarie`), telle que l'ecran la
    /// montre.
    fn de(o: &Objet, salarie: IdSalarie, numero: crate::numeros::NumeroContrat, v: crate::rappel::Versement) -> CarteDeVersement {
        let c = o.carte();
        let carte = crate::saisie::Carte {
            salarie: Some(salarie.clone()),
            nature: c.nature.clone(),
            // Les bornes du contrat, telles que sa carte les lit (`saisie::Carte::contrat`) : un CDDU aux cachets n'ecrit
            // pas de fin, la sienne est son dernier jour joue ; la carte du versement ne porte plus ces jours.
            debut: c.debut_lu(),
            fin: c.fin_lue(),
            numero: Some(numero.clone()),
            lignes: Some(v.lignes.clone()),
            date_paiement: v.date_paiement,
            valide: v.valide.as_ref().map(|f| crate::saisie::Validee { le: Some(f.le), paie_ecrite: None }),
            ..Default::default()
        };
        CarteDeVersement { salarie, numero, carte, versement: v }
    }
}

/// LES CARTES DE L'ECRAN D'UN MOIS (`cartes_de_l_ecran`) : ses engagements qui se lisent (`Stock::du_mois`) et l'adresse
/// de chacun, au meme rang ; ceux qui ne se lisent pas, chacun avec son refus (`stock::CarteRefusee`) ; ses versements de
/// rappels de contrats finis (`CarteDeVersement`) et l'adresse de chacun, au meme rang. Ce que l'ecran montre ; aucun
/// geste d'une carte ne le lit (il va a son adresse).
pub struct CartesDeLEcran {
    pub objets: Vec<Objet>,
    pub adresses: Vec<stock::AdresseDeLaCarte>,
    pub refusees: Vec<stock::CarteRefusee>,
    pub versements: Vec<(CarteDeVersement, stock::AdresseDeLaCarte)>,
    /// Les versements dont le contrat ne se trouve pas, n'est pas fini, ou n'a pas encore de numero d'engagement
    /// (`stock::AdresseDeLaCarte::du_versement`) : leur carte n'a pas d'adresse ; le refus de chacun dit quoi faire.
    pub versements_sans_adresse: Vec<socle::echec::Echec>,
}

/// LES CARTES DE L'ECRAN DE `mois` (`CartesDeLEcran`). Refus : le fichier du mois ne se lit pas, le disque.
pub fn cartes_de_l_ecran(ctx: &Contexte, mois: Mois) -> R<CartesDeLEcran> {
    let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let mut out = CartesDeLEcran { objets: stock.du_mois(mois)?, adresses: stock.adresses_du_mois(mois)?, refusees: stock.refusees_du_mois(mois)?, versements: Vec::new(), versements_sans_adresse: Vec::new() };
    for (salarie, numero, v) in crate::paies::versements_du_mois(&ctx.racine, mois)? {
        // Un versement dont le contrat ne se trouve pas, ou n'est pas fini, se dit seul : il ne ferme pas l'ecran.
        let o = match contrat_fini(ctx, stock.du_contrat(&salarie, &numero), &salarie, &numero, mois) {
            Ok(o) => o,
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => {
                out.versements_sans_adresse.push(e);
                continue;
            }
        };
        match stock::AdresseDeLaCarte::du_versement(&o, mois) {
            Ok(a) => out.versements.push((CarteDeVersement::de(&o, salarie, numero, v), a)),
            Err(e) => out.versements_sans_adresse.push(e),
        }
    }
    Ok(out)
}

/// LE VERSEMENT DE LA CARTE D'ADRESSE `a` A L'ECRAN DE `mois`, lu seul : celui de ce mois du contrat fini de son
/// engagement (`stock::Stock::a_l_adresse`). `None` : la carte est celle d'un engagement. Refus, pour cette carte seule :
/// ce que refuse `a_l_adresse`, un contrat qui n'est pas fini avant ce mois, un versement qui n'y est plus.
pub fn versement_a_l_adresse(ctx: &Contexte, mois: Mois, a: &stock::AdresseDeLaCarte) -> R<Option<CarteDeVersement>> {
    if a.sorte != stock::SorteDeCarte::Versement {
        return Ok(None);
    }
    let o = stock::a_l_adresse(ctx, mois, a)?;
    let c = o.carte();
    let (Some(salarie), Some(numero)) = (c.salarie.clone(), c.numero.clone()) else {
        return Err(stock::plus_la(mois));
    };
    let o = contrat_fini(ctx, Ok(Some(o)), &salarie, &numero, mois)?;
    let v = crate::paies::versement(&ctx.racine, &o, mois)?
        .ok_or_else(|| stock::a_relire(mois, format_args!("{} : le versement des rappels de salaire {} n'y est plus", qui_de(ctx, &o), socle::texte::de(&mois.libelle(Graphie::Accentuee)))))?;
    Ok(Some(CarteDeVersement::de(&o, salarie, numero, v)))
}

/// LE VERSEMENT DE RAPPELS DE `mois` DU CONTRAT FINI `numero` DE `salarie` S'EFFACE, tant qu'il n'est pas valide.
/// Refus : un versement valide (il se modifie d'abord) ; un versement qui garde ce que des DSN ont declare (son montant se
/// met a zero).
pub fn retirer_le_versement(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<()> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let Some(v) = crate::paies::versement(&ctx.racine, &o, mois)? else { return Ok(()) };
    if v.valide.is_some() || !v.declares.is_empty() {
        return Err(socle::refus!(
            "{} : le versement des rappels de salaire {} est validé ou déclaré ; il se modifie, et son montant se met à 0. Rien n'est écrit.",
            qui_de(ctx, &o),
            socle::texte::de(&mois.libelle(Graphie::Accentuee))
        ));
    }
    crate::paies::poser_le_versement(&ctx.racine, &o, mois, None)
}

/// La version presente du contrat fini `numero` de `salarie` (son engagement valide) : celle qu'emporte un envoi qui
/// porte son versement de rappels (`envois::journal::versions_du_mois`).
pub fn valide_du_versement(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<Valide> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    Valide::de(o).ok_or_else(|| socle::refus!("{} : le contrat n° {} n'est pas validé.", ctx.nomme(salarie), numero))
}

/// UNE CORRECTION DUE D'UN VERSEMENT DE RAPPELS (`versements_a_corriger`) : le contrat valide, ce que les DSN en ont
/// declare en dernier, en paie du mois (`None` : rien, la correction le declare en entier), et l'etat present, en paie
/// du mois.
pub struct VersementACorriger {
    pub valide: Valide,
    pub le: Moment,
    pub declare: Option<Paie>,
    pub present: Paie,
}

/// LES VERSEMENTS DE RAPPELS DE `mois` A CORRIGER DANS LA DSN DE `porteur` : chaque versement valide dont l'etat present
/// n'est pas celui qu'une DSN d'avant `porteur` a emporte (`rappel::Versement::declare_par`) et dont les chiffres ne sont
/// pas ceux du dernier etat declare (`rappel::Versement::declares`) ; la correction annule ce dernier, comme celle d'une
/// paie (cahier technique DSN 2026.1, §2.1.2.1 : « une correction est un evenement connu apres la date de cloture de la
/// paie. Il donne lieu a la declaration d'une correction dans la DSN suivante »). Le mois lui-meme se corrige ailleurs :
/// c'est a l'appelant de le dire (`declarations::produire_regularisations::se_corrige_ailleurs`). Un versement en saisie
/// n'est pas une correction.
pub fn versements_a_corriger(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, porteur: Mois, departs: &Departs) -> R<Vec<VersementACorriger>> {
    let mut out = Vec::new();
    for (salarie, numero, v) in compagnie.versements_du_mois(mois)? {
        out.extend(versement_a_corriger(ctx, compagnie, &salarie, &numero, &v, mois, porteur, departs)?);
    }
    Ok(out)
}

/// LE VERSEMENT DE RAPPELS `v` (contrat fini `numero` de `salarie`, dans `mois`) A CORRIGER DANS LA DSN DE `porteur`
/// (`versements_a_corriger`) ; `None` : rien n'est a corriger.
fn versement_a_corriger(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, v: &crate::rappel::Versement, mois: Mois, porteur: Mois, departs: &Departs,
) -> R<Option<VersementACorriger>> {
    let Some(fait) = &v.valide else { return Ok(None) };
    if crate::rappel::Versement::declare_par(fait, departs, salarie, numero, mois, Some(porteur)) {
        return Ok(None);
    }
    let dernier = v.declares.last();
    if dernier.is_some_and(|d| d.memes_chiffres(fait)) {
        return Ok(None);
    }
    // Un etat emporte par une DSN puis modifie s'ecrit dans `declares` (`modifier_le_versement`) : declare sans y etre,
    // un defaut.
    if dernier.is_none() && crate::rappel::Versement::une_dsn_l_a_declare(departs, salarie, numero, mois, Some(porteur)) {
        return Err(socle::echec::erreur(
            socle::echec::Classe::DefautDuLogiciel,
            format!(
                socle::du_logiciel!("{} : le versement des rappels de salaire {} a été déclaré, et ce qui l'a été ne se relit pas dans son entrée."),
                ctx.nomme(salarie),
                socle::texte::de(&mois.libelle(Graphie::Accentuee))
            ),
        ));
    }
    let valide = contrat_fini_valide(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let base = derniere_paie(ctx, compagnie, &valide.objet, mois)?;
    Ok(Some(VersementACorriger { valide, le: fait.le, declare: dernier.map(|d| d.en_paie(&base, mois)), present: fait.en_paie(&base, mois) }))
}

/// LE CONTRAT FINI `numero` DE `salarie` DANS `mois` (`rappel::contrat_fini_au_mois`) : ce que lit le bloc 40 de la DSN
/// de `mois` quand la carte d'un autre contrat du salarie y porte des rappels de salaire de ce contrat fini.
pub fn contrat_fini_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<Paie> {
    let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    Ok(crate::rappel::contrat_fini_au_mois(&derniere_paie(ctx, compagnie, &o, mois)?, mois))
}

/// LES VERSEMENTS DE RAPPELS VALIDES DE `mois`, EN PAIES DE CE MOIS (`rappel::VersementDeRappels::en_paie`) : ce que les
/// etats (`verses_du_mois`) et la DSN du mois lisent a cote des paies des engagements. Un versement en saisie n'y est pas :
/// ce qui n'est pas valide n'est pas paye.
pub fn versements_valides_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<Vec<Paie>> {
    versements_valides_du_mois_parmi(ctx, compagnie, mois, &|_| true)
}

/// Les memes, des seuls salaries que `garder` retient, choisis avant tout calcul : la boite d'une carte ne calcule que
/// les versements de son salarie (« On ne calcule que ce qu'on montre »).
pub fn versements_valides_du_mois_parmi(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, garder: &dyn Fn(&IdSalarie) -> bool) -> R<Vec<Paie>> {
    let mut out = Vec::new();
    for (salarie, numero, v) in compagnie.versements_du_mois(mois)? {
        if !garder(&salarie) {
            continue;
        }
        let Some(fait) = v.valide else { continue };
        let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&salarie, &numero), &salarie, &numero, mois)?;
        out.push(fait.en_paie(&derniere_paie(ctx, compagnie, &o, mois)?, mois));
    }
    Ok(out)
}

/// LA PAIE DU MOIS `r` DE L'ENGAGEMENT `o`, calculee au contexte `ctx` de ce mois avec les rappels de salaire
/// `rappels` (`saisie::Carte::rappels_recus`) : un mois que l'engagement paie ici, par le calcul du mois ; un mois repris
/// d'un ancien logiciel, par la paie que ce moteur refait de sa paie importee (`ecarts::calculee`), qui refuse la ou la
/// comparaison refuse. Rien ne s'ecrit.
fn paie_rappelee(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, o: &Objet, r: Mois, rappels: Vec<crate::LignePaie>) -> R<Paie> {
    let rappels = (!rappels.is_empty()).then_some(rappels);
    if o.couvre(r)? {
        let i = RangDansLeMois::du_premier(&compagnie.du_mois(r)?, |x| x.place == o.place).ok_or_else(|| socle::refus!("{} ne touche pas {}", qui_de(ctx, o), r))?;
        let (mut data, places, _) = compagnie.saisie_des_rangs(r, &[i])?;
        let j = *places.get(&i).ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"))?;
        if let Some(e) = data.engagements.get_mut(j) {
            e.rappels_recus = rappels;
        }
        let s = crate::charger_donnees(ctx, compagnie, &data, crate::LectureDesCartes::Saisie, &[])?;
        return s.paies.into_iter().nth(j).ok_or_else(|| socle::refus!("le calcul du mois n'a pas cette paie"));
    }
    match crate::importe::Importe::de(o.clone()) {
        Some(imp) if imp.paies().contains_key(&r) => crate::ecarts::calculee(&ctx.lu, ctx.aujourdhui, compagnie, &imp, r, rappels),
        _ => Err(socle::refus!("{} n'est pas un mois que ce contrat a payé", r.libelle(socle::mois::Graphie::Accentuee))),
    }
}

/// LA SAISIE DE `mois` QUE LE CALCUL DES ENGAGEMENTS DE RANGS `rangs` LIT (`calculer_les_rangs`), au stock
/// (`stock`) : la place de chacun dans le calcul, et les engagements du mois.
pub(crate) fn saisie_des_rangs(
    lu: &LuDeLaCompagnie,
    stock: &stock::Stock,
    mois: Mois,
    rangs: &[RangDansLeMois],
) -> R<(crate::saisie::VueDuMois, BTreeMap<RangDansLeMois, usize>, Vec<Objet>)> {
    let mut data = stock.vue_du_mois(mois)?.ok_or_else(|| socle::refus!("{} : aucune saisie", mois))?;
    let mut tous = std::mem::take(&mut data.engagements);
    let salaries: Vec<IdSalarie> =
        rangs.iter().map(|i| i.dans(&tous).and_then(|e| e.salarie.clone()).ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))).collect::<R<_>>()?;
    // Le calcul de ces salaries prend leurs autres cartes validees du mois : celle qui ne se lit pas le fait refuser ; celle
    // d'un autre salarie ne le regarde pas.
    for s in &salaries {
        stock.les_validees_de_se_lisent(lu, mois, Some(s))?;
    }
    let mut gardes = Vec::new();
    // La place, dans le calcul, de chaque engagement du mois qu'il prend.
    let mut places: BTreeMap<RangDansLeMois, usize> = BTreeMap::new();
    let objets = stock.du_mois(mois)?;
    poser_les_paies_ecrites(&lu.racine, mois, &objets, &mut tous, |e| e.salarie.as_ref().is_some_and(|s| salaries.contains(s)))?;
    for (i, mut e) in RangDansLeMois::de_chacun(tous) {
        let des_siens = e.salarie.as_ref().is_some_and(|s| salaries.contains(s));
        if rangs.contains(&i) && e.valide.is_none() {
            e.valide = Some(crate::saisie::Validee::default());
        }
        if des_siens && e.valide.is_some() {
            places.insert(i, gardes.len());
            gardes.push(e);
        }
    }
    data.engagements = gardes;
    Ok((data, places, objets))
}

/// Deux paies ecrites disent-elles les memes chiffres : tout sauf ce qu'elles disent en mots ? Rien ne se recopie : ce
/// qui est a refaire se compare a chaque lecture de l'etat d'un mois, pour chaque envoi parti.
fn chiffres_egaux(a: &PaieEcrite, b: &PaieEcrite) -> bool {
    egales_sans_avis(&a.paie, &b.paie) && emplois_declares(a) == emplois_declares(b) && a.pas == b.pas && a.conges_sans_avis() == b.conges_sans_avis()
}

/// Deux paies ecrites font-elles le MEME BULLETIN (`PaieEcrite::ce_que_le_bulletin_dit`) ? La seule reponse, que lisent
/// ce qui s'annonce a refaire (`a_refaire_parmi`) et les numeros que la page garde (`numerotee`).
fn meme_bulletin(a: &PaieEcrite, b: &PaieEcrite) -> bool {
    chiffres_egaux(&a.ce_que_le_bulletin_dit(), &b.ce_que_le_bulletin_dit())
}

/// L'EMPLOI QU'UNE PAIE ECRITE DECLARE, sur la fiche de sa paie puis sur celle de chaque periode (`FichesDuCalcul`) : la
/// fiche du salarie sous l'emploi de l'engagement (`droit::emplois::emploi_de`). C'est lui qui se compare, et pas la forme
/// de l'emploi de l'engagement (`FormeDEngagement::emploi`, que `egales_sans_avis` laisse de cote) : une carte qui a
/// ecrit l'emploi que sa case montrait (`engagement::emploi_montre`) le porte tout entier, et sa paie recalculee declare
/// le meme emploi que celle qui le lisait a la fiche. Ses six champs declares se comparent, pas son libelle lisible
/// (`emploi_affichage`), que la DSN ne declare pas : il ne fait pas de rectificatif.
fn emplois_declares(p: &PaieEcrite) -> Vec<droit::emplois::EmploiEcrit> {
    std::iter::once(&p.fiches.paie)
        .chain(&p.fiches.periodes)
        .map(|s| {
            let f = &s.fiche;
            droit::emplois::EmploiEcrit {
                emploi: f.emploi.clone(),
                pcs_ese: f.pcs_ese.clone(),
                code_emploi_ft: f.code_emploi_ft.clone(),
                statut: f.statut,
                statut_conventionnel: f.statut_conventionnel,
                statut_categoriel_rc: f.statut_categoriel_rc,
            }
        })
        .collect()
}

/// LES CODES D'EMPLOI QUE LA DSN CORRIGE d'une paie ecrite : son emploi declare (`emplois_declares`) sans son libelle. Un code
/// declare a tort (statut, PCS, code emploi) se declare « dans la DSN du mois où le service prend connaissance de ces
/// modifications », meme quand aucun montant ne change ; le libelle, lui, est « sans impact direct sur la protection
/// sociale », et « seule vaut la dernière valeur déclarée pour un mois donné » (cahier technique DSN, § 2.1.2.5.2 et § 2.1.2.4.1,
/// `atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt`).
fn codes_d_emploi(p: &PaieEcrite) -> Vec<droit::emplois::EmploiEcrit> {
    emplois_declares(p).into_iter().map(|e| droit::emplois::EmploiEcrit { emploi: None, ..e }).collect()
}

/// Deux paies egales hors de leurs avertissements, ceux de leurs periodes compris, et hors de la part que l'abattement de
/// la CSG a abattue (`calcul::Contenu::part_abattue_csg`) : elle n'est ni payee, ni cotisee, ni declaree, et une paie ecrite
/// avant qu'elle s'ecrive ne la porte pas ; ce qu'elle change dans la paie (l'assiette de la CSG) se compare, lui. Les
/// heures de travail d'une ligne (`LigneBrut::heures_faites`) non plus : le bulletin les dit, une paie ecrite avant
/// qu'elles s'ecrivent ne les porte pas, et ses heures (`heures_annexes`) se comparent. Le detail que les jours des lignes
/// inscrivent au contrat non plus (`LignePaie::sans_le_detail`) : seul le contrat le lit, et il se change par un avenant.
/// Une paie
/// dont aucun montant ne change ne se rectifie pas, et sa paie revalidee s'ecrit avec elle (`paies_a_valider`). Une ligne de
/// cotisation dont la base et les deux montants sont nuls ne porte aucun chiffre : qu'une paie l'imprime et l'autre non
/// (la tranche 2 ou la contribution d'equilibre technique qui ne sont pas dues, `calcul::calculer`) n'est pas un ecart.
/// Une assiette qu'une seule des deux paies ecrit (`Paie::bases`) ne se compare pas non plus : ce qu'elle porte se lit
/// dans les lignes et les montants, qui se comparent. Les tranches de l'annee de la retraite d'un intermittent non cadre
/// (`t1_annuelle`, `t2_annuelle`, `cet_annuelle`, `calcul::calculer`, 7.6) sont les bases de ses lignes `retraite_t1`,
/// `retraite_t2` et `cet` ; la base 43 d'un cadre intermittent est sa tranche 1 journaliere, que les deux paies
/// ecrivent.
fn egales_sans_avis(a: &FormeDePaie<Avis>, b: &FormeDePaie<Avis>) -> bool {
    // `None` : les deux paies n'ont pas le meme nombre de periodes, elles different.
    fn sans_avis(p: &FormeDePaie<Avis>, autre: &FormeDePaie<Avis>) -> Option<FormeDePaie<Avis>> {
        if p.periodes.len() != autre.periodes.len() {
            return None;
        }
        Some(FormeDePaie {
            avertissements: Vec::new(),
            part_abattue_csg: None,
            // Le libelle d'une ligne est un mot, que le catalogue livre peut renommer (« Cachet de représentation ») : une
            // paie deja declaree dont seul un libelle change ne se rectifie pas.
            remuneration: p.remuneration.iter().map(|l| crate::calcul::LigneBrut { heures_faites: None, libelle: String::new(), ..l.clone() }).collect(),
            // L'emploi se compare tel que la paie le declare (`emplois_declares`).
            engagement: crate::paie_ecrite::FormeDEngagement {
                lignes: p.engagement.lignes.iter().map(crate::ligne::LignePaie::sans_le_detail).collect(),
                emploi: Default::default(),
                ..p.engagement.clone()
            },
            lignes: p
                .lignes
                .iter()
                .filter(|l| !(l.base.est_nulle() && l.montant_pat.est_nul() && l.montant_sal.est_nul()))
                .map(|l| crate::calcul::LigneCotisation { libelle: String::new(), ..l.clone() })
                .collect(),
            bases: p.bases.iter().filter(|(a, _)| autre.bases.contains_key(*a)).map(|(a, b)| (*a, b.clone())).collect(),
            periodes: p.periodes.iter().zip(&autre.periodes).map(|(q, o)| sans_avis(q, o)).collect::<Option<_>>()?,
            ..p.clone()
        })
    }
    matches!((sans_avis(a, b), sans_avis(b, a)), (Some(x), Some(y)) if x == y)
}

/// Le moment d'un geste, a l'heure du moteur.
fn maintenant() -> Moment {
    socle::temps::secondes().a_la_seconde()
}


/// La saisie d'un engagement telle qu'une version la garde.
fn saisie_de(o: &Objet) -> stock::Saisie {
    o.brut.saisie.clone()
}

/// Deux paies ecrites ont-elles lu la meme chose hors de la saisie de leur engagement : la fiche du salarie (`fiches`,
/// `FichesDuCalcul::memes_que`) et la saisie du mois (`MOIS_LU`) ? Ce qui a ete declare se relit dessus
/// (`paie_declaree`) : qu'il change, et la version change.
fn meme_lu(p: &PaieEcrite, q: &PaieEcrite) -> bool {
    p.fiches.memes_que(&q.fiches) && p.saisie_du_mois == q.saisie_du_mois
}

/// Les chapitres `b` (`{<mois>: <page ou refus>}`) disent-ils, pour chaque mois de `a`, les memes chiffres, lus sur les
/// memes fiches et la meme saisie du mois, ou le meme refus ? Un mois que `b` ajoute (un contrat sans terme qui entre
/// dans un mois de plus) ne change rien de ce que disait `a`.
fn memes_chiffres(a: &BTreeMap<Mois, crate::paies::Chapitre>, b: &BTreeMap<Mois, crate::paies::Chapitre>) -> bool {
    a.iter().all(|(m, x)| {
        b.get(m).is_some_and(|y| match (x.ecrite(), y.ecrite()) {
            (Some(p), Some(q)) => chiffres_egaux(p, q) && meme_lu(p, q),
            (None, None) => true,
            _ => false,
        })
    })
}

/// LA VERSION QUE PREND LE PRESENT quand la validation `actuelle` de `o` est remplacee le `le` : si un envoi est parti
/// sur elle (`siens`), elle se garde, datee, dans les versions de l'engagement, ses paies des mois que les chapitres
/// `nouveaux` changent sous son numero (`paies::garder_la_version`), et le present prend le numero suivant ; sinon le present garde son numero
/// `n`, sans historique : la derniere version passee, qui lisait sa paie dans la sienne la ou `n` ne l'avait pas changee,
/// garde alors la sienne avant qu'elle change. Sans quoi ce qu'une DSN a declare se perdrait, et sa correction avec.
fn nouvelle_version(racine: &Path, o: &mut Objet, actuelle: &stock::Validation, n: VersionDeLEngagement, siens: &[Depart], le: Moment, nouveaux: &BTreeMap<Mois, crate::paies::Chapitre>) -> R<VersionDeLEngagement> {
    if !siens.iter().any(|d| d.version == n) {
        if let Some(passee) = o.brut.versions.iter().map(|v| v.version).max() {
            crate::paies::garder_la_version(racine, o, passee, nouveaux)?;
        }
        return Ok(n);
    }
    crate::paies::garder_la_version(racine, o, n, nouveaux)?;
    let (saisie, illisible) = sa_saisie_gardee(o, actuelle);
    let passee = stock::VersionPassee { version: n, valide_le: actuelle.le, remplacee_le: le, saisie, illisible };
    o.brut_mut().versions.push(passee);
    Ok(n.suivante())
}

/// La saisie que la validation `v` de `o` laisse a sa version passee ; celle d'une carte a refaire (`stock::ARefaire`) ne
/// dit pas ce qui avait ete valide : elle se garde telle que le fichier la portait.
fn sa_saisie_gardee(o: &Objet, v: &stock::Validation) -> (Option<stock::Saisie>, Option<socle::forme::ValeurIllisible>) {
    match o.brut.a_refaire.as_ref().and_then(stock::ARefaire::saisie_validee_illisible) {
        Some(x) => (None, Some(x)),
        None => (v.saisie.clone(), None),
    }
}

/// Une paie presente de `o` ne se lit-elle plus (`paies::Chapitre::illisible`) ? « Modifier l'engagement » la recalcule.
pub fn une_page_ne_se_lit_plus(ctx: &Contexte, o: &Objet) -> R<bool> {
    Ok(crate::paies::presentes(&ctx.racine, o)?.values().any(|c| c.illisible().is_some()))
}

/// LES AUTRES CARTES A REFAIRE DU SALARIE DE `o` (`stock::ARefaire`), validees : completees (`completes`), leurs paies
/// attendent leur calcul ; ou pas encore. Le calcul de l'une lit les autres : il les veut toutes completes.
pub fn autres_a_refaire(ctx: &Contexte, o: &Objet, completes: bool) -> R<Vec<Objet>> {
    let salarie = o.carte().salarie.as_ref();
    let marquee = |x: &Objet| x.brut.a_refaire.as_ref().is_some_and(|a| a.validee && a.complete() == completes);
    Ok(crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?
        .objets()?
        .into_iter()
        .filter(|x| x.place != o.place && x.est_valide() && !x.est_non_actif() && salarie.is_some() && x.carte().salarie.as_ref() == salarie && marquee(x))
        .collect())
}

/// Les engagements `voulus`, tels que le stock les tient maintenant, valides.
pub fn valides_maintenant(ctx: &Contexte, voulus: &[Objet]) -> R<Vec<Valide>> {
    let tous = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()?;
    Ok(tous.into_iter().filter(|x| voulus.iter().any(|y| y.place == x.place)).filter_map(Valide::de).collect())
}

/// LA CARTE `o` COMPLETEE D'UN MOIS, SES PAIES PAS ENCORE RECALCULEES : `a` dit ce qui y manque encore, ou une autre carte du
/// salarie attend d'etre completee. Sa saisie s'ecrit, sa validation reste, et ses paies telles qu'elles sont ecrites ; ce
/// qui a besoin d'elle attend toujours. Refus : elle change de salarie ou de numero, ses paies ne seraient plus les siennes.
fn completee_sans_calcul(ctx: &Contexte, mut o: Objet, a: stock::ARefaire) -> R<Valide> {
    let saisie = saisie_de(&o);
    let e = o.brut_mut();
    let mut v = e.valide.take().or_else(|| e.precedente.take()).ok_or_else(|| socle::refus!("validation illisible"))?;
    if v.saisie.as_ref().is_some_and(|s| s.carte.salarie != saisie.carte.salarie || s.carte.numero != saisie.carte.numero) {
        return Err(socle::refus!("{} : compléter d'abord les cartes à compléter ; le salarié se change ensuite. Rien n'est écrit.", qui_de(ctx, &o)));
    }
    v.saisie = Some(saisie);
    e.valide = Some(v);
    e.precedente = None;
    e.a_refaire = Some(a);
    stock::ecrire_a_sa_place(ctx, &mut o)?;
    Valide::de(o).ok_or_else(|| socle::refus!("validation illisible"))
}

/// « VALIDER L'ENGAGEMENT » : l'engagement `o` de l'ecran de `mois` ecrit sa saisie telle qu'elle est, et
/// la page de chacun de ses chapitres, d'un coup (`paies_a_valider`), chacune dans le fichier de son mois (`paies`) ; une
/// paie de la validation d'avant dont le mois n'est plus son chapitre s'efface. Revalide, seuls les chapitres que le
/// changement de sa saisie touche se recalculent (`chapitres_touches`) ; les autres restent tels qu'ils sont ecrits.
/// Refaite aux memes chiffres, une paie ecrite garde ses numeros. Une validation qui change ce qu'un envoi a emporte fait
/// une version (`nouvelle_version`) ; une validation qui ne change rien garde le numero. Un chapitre dont le calcul
/// refuse s'ecrit refuse, a la place de sa page (`paies::Chapitre`). Une erreur du logiciel ne laisse rien d'ecrit : la
/// validation s'ecrit dans un brouillon (`stock::Brouillon`), le sien ou celui du geste qui l'a ouvert.
/// Un CDI valide rouvre la fin du CDD qu'il poursuit (`rouvrir_le_cdd_qui_precede`).
pub fn valider(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, o: Objet, departs: &Departs) -> R<Valide> {
    pas_avant_un_solde_valide(ctx, &o)?;
    let brouillon = stock::Brouillon::au_besoin(&ctx.racine);
    let v = valider_dans_le_brouillon(ctx, compagnie, mois, o, departs, ChapitresTouches::default())?;
    // Completee sans calcul (`completee_sans_calcul`), ses paies n'ont pas bouge.
    if v.objet().brut.a_refaire.as_ref().is_some_and(|a| a.validee) {
        if let Some(b) = brouillon {
            b.ecrire()?;
        }
        return Ok(v);
    }
    // Une carte dont un mois, jusqu'au sien, ne se calcule pas ne se valide pas (Leandre, ticket #870) : son refus se dit,
    // et rien ne s'ecrit (le brouillon tombe). Un chapitre d'apres peut attendre sa valeur (`Chapitre::Refus`).
    for (m, c) in crate::paies::presentes(&ctx.racine, v.objet())?.range(..=mois) {
        if let Err(e) = c.page() {
            return Err(socle::echec::Echec { phrase: format!("{} : {} Rien n'est écrit.", m.libelle(Graphie::Accentuee), e.phrase), ..e });
        }
    }
    // Un CDI qui commence a l'issue d'un CDD du meme salarie en retire l'indemnite de fin de contrat (L1243-8).
    let carte = v.objet().carte();
    if let (Some(s), Some(debut)) = (carte.salarie.clone(), carte.debut) {
        if carte.nature_lue()?.duree_indeterminee {
            rouvrir_le_cdd_qui_precede(ctx, compagnie, &s, debut, departs)?;
        }
    }
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(v)
}

/// UNE PAIE AU MOIS NE SE VALIDE PAS AVANT LE SOLDE DEJA VALIDE D'UN AUTRE CONTRAT AU MOIS DU SALARIE : ce solde compte
/// ses conges sur les paies d'avant lui (`solde`, L3141-28), et une paie validee ne se recalcule pas d'elle-meme. Une paie
/// au mois se paie a son mois (« Le paiement de la rémunération est effectué une fois par mois », C. trav. L3242-1,
/// `atelier/reference/sources/code-du-travail/xml/L3242-1.xml`) : le cas ne vient que du desordre, et il se refuse
/// (Leandre, 10/12/2026, ticket #871). Seule la premiere validation d'un engagement au mois s'y regarde.
fn pas_avant_un_solde_valide(ctx: &Contexte, o: &Objet) -> R<()> {
    let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    if o.est_valide() || o.brut.precedente.is_some() || !o.mensuel()? {
        return Ok(());
    }
    let Some(salarie) = o.carte().salarie.as_ref() else { return Ok(()) };
    for x in stock.objets()? {
        if x.place == o.place || !x.est_valide() || x.est_non_actif() || x.importe_seul() || x.carte().salarie.as_ref() != Some(salarie) || !x.mensuel()? {
            continue;
        }
        let Some(fin) = x.carte().fin_lue().map(|f| f.mois_civil()) else { continue };
        if fin > o.premier_mois() && crate::paies::presentes(&ctx.racine, &x)?.contains_key(&fin) {
            return Err(socle::refus!(
                "{} : sa paie {}, qui solde son contrat payé au mois, est déjà validée ; une paie au mois {} ne se valide \
                 pas après elle. Pour la faire, retirez d'abord l'engagement {}, validez celui-ci, puis refaites {}.",
                qui_de(ctx, &o),
                socle::texte::de(&fin.libelle(Graphie::Accentuee)),
                socle::texte::de(&o.premier_mois().libelle(Graphie::Accentuee)),
                socle::texte::de(&fin.libelle(Graphie::Accentuee)),
                fin.libelle(Graphie::Accentuee),
            )
            .selon(&droit::avis::textes()?.salaire_mensuel));
        }
    }
    Ok(())
}

/// CE QU'UNE VALIDATION DE `o` REPREND DE LA SIENNE D'AVANT : celle-ci (`deja`, presente ou gardee quand on l'a
/// modifie), et si elle se reprend (`precedente` : elle dit sa version et sa saisie, `a_revalider` ; sinon tout se
/// recalcule, en version 1) ; ses paies sous le numero qu'elle portait (`anciennes`, lues sur `avant`, l'engagement tel
/// qu'elle l'a ecrit, que `lire_les_anciennes` lit), et celles qui se gardent (`gardees` : toutes si elle se reprend, aucune sinon).
struct Reprise {
    deja: Option<stock::Validation>,
    precedente: Option<stock::Validation>,
    anciennes: BTreeMap<Mois, crate::paies::Chapitre>,
    gardees: BTreeMap<Mois, crate::paies::Chapitre>,
}

impl Reprise {
    fn de(ctx: &Contexte, o: &Objet, lire_les_anciennes: impl FnOnce() -> R<BTreeMap<Mois, crate::paies::Chapitre>>) -> R<Reprise> {
        let deja = o.brut.precedente.clone().or_else(|| o.brut.valide.clone());
        let precedente = deja.clone().filter(|p| a_revalider(ctx, o, stock::Version::Presente(p)).is_none());
        let anciennes = if deja.is_some() { lire_les_anciennes()? } else { BTreeMap::new() };
        let gardees = if precedente.is_some() { anciennes.clone() } else { BTreeMap::new() };
        Ok(Reprise { deja, precedente, anciennes, gardees })
    }
}

/// « Valider l'engagement » (`valider`), un brouillon ouvert. `rouvert` : les chapitres que touche ce qui rouvre l'engagement
/// (`rouvrir`, `rouvrir_pour_des_taux`), sans compter ceux que sa saisie change. `compteur` : le premier chapitre ecrit dont le compteur de conges
/// se relit parce qu'un autre engagement du salarie a change le sien (`le_compteur_suit`). Si le compteur d'un de ses
/// chapitres change, il suit dans les autres engagements du salarie ; ceux qu'elle fait refaire se refont l'un apres
/// l'autre (`Suites`), jamais l'un dans l'autre.
fn valider_dans_le_brouillon(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, o: Objet, departs: &Departs, rouvert: ChapitresTouches) -> R<Valide> {
    let mut suites = Suites::default();
    let v = valider_celui_ci(ctx, compagnie, mois, o, departs, rouvert, None, &mut suites)?;
    while let Some(s) = suites.prochaine(ctx)? {
        let premier = s.engagement.premier_mois();
        valider_celui_ci(ctx, compagnie, premier, tel_qu_il_est(ctx, &s.engagement, premier)?, departs, ChapitresTouches::default(), s.compteur, &mut suites)?;
    }
    Ok(v)
}

/// UN ENGAGEMENT QUE LA VALIDATION D'UN AUTRE DU MEME SALARIE FAIT REFAIRE : son compteur de conges a relire a partir de
/// ce mois (`le_compteur_suit`), ou, sans mois, une carte completee dont les paies attendaient leur calcul.
struct Suite {
    engagement: Objet,
    compteur: Option<Mois>,
}

/// LES ENGAGEMENTS QUI RESTENT A REFAIRE apres une validation, dans l'ordre ou ils se font ; et, de chacun deja refait, le
/// dernier mois d'ou il l'a ete et combien de fois il l'a ete sans avancer.
#[derive(Default)]
struct Suites {
    a_faire: std::collections::VecDeque<Suite>,
    faits: Vec<(stock::PlaceEcrite, Option<Mois>, usize)>,
}

impl Suites {
    /// Un compteur ne change que les mois d'apres : d'un contrat a l'autre, chaque relecture part d'un mois plus tardif.
    /// Plusieurs contrats a la fois peuvent en faire revenir une en arriere, quelques fois ; au-dela, les compteurs se
    /// renvoient l'un a l'autre et ne se fixeront pas.
    const SANS_AVANCER: usize = 12;

    fn ajouter(&mut self, s: Suite) {
        // Deja en attente, il ne se refait qu'une fois, a partir du premier des deux mois.
        match self.a_faire.iter_mut().find(|x| x.engagement.place == s.engagement.place && x.compteur.is_some() == s.compteur.is_some()) {
            Some(deja) => deja.compteur = deja.compteur.min(s.compteur),
            None => self.a_faire.push_back(s),
        }
    }

    /// Le prochain a refaire ; `None` : tout est fait. Refus, un defaut du logiciel : les compteurs de conges des contrats
    /// du salarie ne se fixent pas, et rien ne s'ecrit pour lui.
    fn prochaine(&mut self, ctx: &Contexte) -> R<Option<Suite>> {
        let Some(s) = self.a_faire.pop_front() else { return Ok(None) };
        let place = s.engagement.place;
        match self.faits.iter_mut().find(|(p, ..)| *p == place) {
            None => self.faits.push((place, s.compteur, 0)),
            Some((_, dernier, _)) if s.compteur > *dernier => *dernier = s.compteur,
            Some((_, dernier, sans_avancer)) => {
                *dernier = s.compteur;
                *sans_avancer += 1;
                if *sans_avancer > Suites::SANS_AVANCER {
                    let phrase = format!(socle::du_logiciel!("{} : les paies de ses contrats se font refaire l'une l'autre, sans fin."), qui_de(ctx, &s.engagement));
                    return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, phrase));
                }
            }
        }
        Ok(Some(s))
    }
}

/// La validation du seul engagement `o` (`valider_dans_le_brouillon`) ; ce qu'elle fait refaire s'ajoute a `suites`.
fn valider_celui_ci(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, mut o: Objet, departs: &Departs, mut rouvert: ChapitresTouches, compteur: Option<Mois>, suites: &mut Suites,
) -> R<Valide> {
    let racine = &ctx.racine;
    // UNE CARTE A REFAIRE (`stock::ARefaire`) : validee, elle ne se recalcule pas sur ce qui en reste, elle se modifie
    // d'abord, mois par mois. Complete, et les autres du salarie aussi, on ne sait pas ce qui y change : tous ses chapitres
    // se recalculent.
    let refaite = o.brut.a_refaire.as_ref().filter(|a| a.validee).cloned();
    if let Some(a) = &refaite {
        if o.est_valide() && !a.complete() {
            return Err(socle::refus!("{} : {}", qui_de(ctx, &o), a.dit()));
        }
        let reste = a.sans_le_mois(&o, mois)?;
        if !reste.complete() || !autres_a_refaire(ctx, &o, false)?.is_empty() {
            return completee_sans_calcul(ctx, o, reste);
        }
        rouvert.depuis(o.premier_mois());
    }
    // Le numero du contrat d'abord : la paie de chaque mois le porte, et le calcul lit l'engagement ecrit.
    let avant = o.clone();
    let le = maintenant();
    crate::numeros::a_la_validation(ctx, &mut o, le, departs)?;
    avec_l_emploi_montre(ctx, &mut o)?;
    if o.brut != avant.brut {
        stock::ecrire_a_sa_place(ctx, &mut o)?;
    }
    let siens = ses_departs(&o, departs).to_vec();
    let Reprise { deja, precedente, anciennes, mut gardees } = Reprise::de(ctx, &o, || crate::paies::presentes(racine, &avant))?;
    // « Modifier l'engagement » recalcule la page qui ne se lit plus.
    if !o.est_valide() {
        rouvert.seuls.extend(anciennes.iter().filter(|(_, c)| c.illisible().is_some()).map(|(m, _)| *m));
    }
    // SES CHAPITRES vont jusqu'a douze mois apres le mois valide, et au moins jusqu'au present ; ceux qu'il avait deja, et
    // les mois dont la paie est ecrite, restent les siens.
    let ses_chapitres = deja.as_ref().and_then(|v| v.chapitres_jusqu_a).into_iter().chain(anciennes.keys().last().copied()).chain([mois_present(ctx)]).fold(mois.apres(DOUZE_MOIS)?, Mois::max);
    // Revalide sans etre rouvert (un imprevu), il touche des maintenant ses chapitres neufs : leur calcul le trouve dans
    // leur mois (`rang_dans`). Une validation ecrite sans limite les touche tous deja.
    if let Some(v) = o.brut_mut().valide.as_mut().filter(|v| v.chapitres_jusqu_a.is_some_and(|d| d < ses_chapitres)) {
        v.chapitres_jusqu_a = Some(ses_chapitres);
        stock::ecrire_a_sa_place(ctx, &mut o)?;
    }
    let saisie = saisie_de(&o);
    let chapitres: Vec<Mois> = o.mois_couverts(ses_chapitres)?.into_iter().filter(|m| *m <= ses_chapitres).collect();
    let touches = chapitres_touches(&o, precedente.as_ref().and_then(|p| p.saisie.as_ref()), &chapitres, rouvert, &ctx.lu.catalogues)?;
    let paies = paies_a_valider(ctx, compagnie, &o, &chapitres, &mut gardees, &touches, compteur, &siens)?;
    // Une page qui ne se lisait plus, refaite telle qu'elle etait ecrite : la version d'avant la garde ainsi.
    for (m, f) in gardees.iter().filter(|(m, f)| f.ecrite().is_some() && anciennes.get(m).is_some_and(|c| c.illisible().is_some())) {
        crate::paies::poser(racine, &o, *m, Some(f.clone()))?;
    }
    // Le premier mois ou le compteur de conges ecrit change (une page qui en porte un, ou n'en porte plus).
    fn compteur_de(c: Option<&crate::paies::Chapitre>) -> Option<(&Option<crate::conges::CompteurConges>, &Option<crate::conges::Avant>)> {
        c.and_then(crate::paies::Chapitre::ecrite).map(|p| (&p.conges, &p.conges_avant)).filter(|(c, a)| c.is_some() || a.is_some())
    }
    let compteur_change_en = anciennes.keys().chain(paies.keys()).copied().filter(|m| compteur_de(anciennes.get(m)) != compteur_de(paies.get(m))).min();
    // Une validation qui ne change rien garde sa version et la date de celle-ci : la version est la meme.
    let (version, le) = match precedente.as_ref().and_then(|p| Some((p, p.version?))) {
        // Ce que la validation d'avant garde d'une carte a refaire n'est pas ce qu'elle disait : ses chiffres seuls le disent.
        Some((p, n)) if refaite.is_none() && p.saisie.as_ref() != Some(&saisie) || !memes_chiffres(&gardees, &paies) => (nouvelle_version(racine, &mut o, p, n, &siens, le, &paies)?, le),
        Some((p, n)) => (n, p.le),
        None => (VersionDeLEngagement::premiere(), le),
    };
    // Sous un autre numero, la validation d'avant n'a plus de paies ; sous le meme, ses mois que celle-ci ne couvre plus.
    if deja.is_some() && avant.carte().numero != o.carte().numero {
        crate::paies::effacer(racine, &avant)?;
    } else {
        for m in anciennes.keys().filter(|m| !paies.contains_key(*m)) {
            crate::paies::poser(racine, &o, *m, None)?;
        }
    }
    for (m, p) in paies {
        crate::paies::poser(racine, &o, m, Some(p))?;
    }
    let mois_a_completer = o.mois_a_completer();
    let e = o.brut_mut();
    e.precedente = None;
    // Une modification a completer par-dessus une carte validee le reste.
    if e.brouillon.is_none() || refaite.is_some() {
        e.a_refaire = None;
    }
    e.valide = Some(stock::Validation { le, version: Some(version), saisie: Some(saisie), chapitres_jusqu_a: Some(ses_chapitres), mois_a_completer });
    stock::ecrire_a_sa_place(ctx, &mut o)?;
    if let Some(m) = compteur_change_en {
        le_compteur_suit(ctx, &o, m, suites)?;
    }
    // Les autres cartes du salarie deja completees l'attendaient : leurs paies se recalculent, l'une appelant la suivante.
    if refaite.is_some() {
        if let Some(x) = autres_a_refaire(ctx, &o, true)?.into_iter().next() {
            suites.ajouter(Suite { engagement: x, compteur: None });
        }
    }
    Valide::de(o).ok_or_else(|| socle::refus!("validation illisible"))
}

/// L'EMPLOI QUE LA CASE « Métier » MONTRE S'ECRIT A LA VALIDATION (Leandre, 16/12/2026 : « ce qu'on voit dans la case est
/// ce qui est enregistré ») : un engagement en saisie (jamais valide, ou rouvert par « Modifier l'engagement ») dont la
/// carte ne choisit pas de metier ecrit sur sa saisie l'emploi que sa paie declare et son libelle
/// (`crate::emploi_montre`), dans la meme ecriture que sa validation ; il ne relit plus la fiche de son salarie. Un
/// engagement deja valide qu'on revalide sans le rouvrir (un imprevu, le compteur de conges qui suit) garde sa saisie.
/// Ce qui ne se lit pas n'ecrit rien : le calcul qui suit le dit ; le disque qui refuse remonte.
fn avec_l_emploi_montre(ctx: &Contexte, o: &mut Objet) -> R<()> {
    if o.brut.valide.is_some() {
        return Ok(());
    }
    let qui = qui_de(ctx, o);
    let Some((emploi, libelle)) = socle::echec::de_cote(crate::emploi_montre(ctx, o.carte(), &qui))?.flatten() else { return Ok(()) };
    let carte = &mut o.brut_mut().saisie.carte;
    carte.emploi = Some(emploi);
    carte.emploi_affichage = Some(libelle);
    Ok(())
}

/// LE COMPTEUR DE CONGES SUIT LE SALARIE D'UN ENGAGEMENT A L'AUTRE (un CDD puis un CDI) : le compteur ecrit de `o` a
/// change en `mois` ; chaque autre engagement valide de son salarie qui a un chapitre ecrit d'apres relit le compteur de
/// ses chapitres a partir du premier de ceux-la (`compteur_reporte`, par `valider_celui_ci`), dans le brouillon
/// ouvert, dans l'ordre de leur premier mois : le compteur avant un mois se lit sur toutes les paies du salarie
/// (`conges::compteur_ecrit`). Rien d'autre ne s'y recalcule ; un chapitre dont la paie lit le compteur se recalcule
/// (`compteur_reporte`). Ils s'ajoutent a `suites`.
fn le_compteur_suit(ctx: &Contexte, o: &Objet, mois: Mois, suites: &mut Suites) -> R<()> {
    let Some(salarie) = o.carte().salarie.as_ref() else { return Ok(()) };
    let mut autres: Vec<Objet> = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?
        .objets()?
        .into_iter()
        .filter(|x| x.place != o.place && x.est_valide() && !x.est_non_actif() && !x.importe_seul() && x.carte().salarie.as_ref() == Some(salarie))
        // Une carte a refaire relira son compteur quand elle sera completee.
        .filter(|x| !x.brut.a_refaire.as_ref().is_some_and(|a| a.validee))
        .collect();
    autres.sort_by_key(Objet::premier_mois);
    for x in autres {
        let Some(depuis) = crate::paies::presentes(&ctx.racine, &x)?.into_keys().find(|m| *m > mois) else { continue };
        suites.ajouter(Suite { engagement: x, compteur: Some(depuis) });
    }
    Ok(())
}

/// LES CHAPITRES QU'UNE REVALIDATION TOUCHE (`chapitres_touches`) : chacun a partir d'un mois (`a_partir_de`), et des
/// mois seuls (`seuls`). Les autres chapitres gardent leur page telle qu'elle est ecrite.
///
/// Les chapitres qu'une revalidation touche, lus champ par champ dans ce qui change de la saisie qu'elle remplace à la
/// sienne : `etats::chapitres_touches`) : à partir d'un mois (un terme, une borne, un imprévu), et des mois seuls (un
/// fait) ; les autres gardent leur page.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ChapitresTouches {
    /// Le mois a partir duquel chaque chapitre est touche ; `None` : aucun.
    a_partir_de: Option<Mois>,
    /// Les mois touches seuls.
    seuls: std::collections::BTreeSet<Mois>,
}

impl ChapitresTouches {
    /// Chaque chapitre a partir de `m` est touche (et ceux que `self` touchait deja).
    fn depuis(&mut self, m: Mois) {
        self.a_partir_de = self.a_partir_de.into_iter().chain([m]).min();
    }

    /// Le chapitre `m` est-il touche ?
    fn touche(&self, m: Mois) -> bool {
        self.a_partir_de.is_some_and(|d| m >= d) || self.seuls.contains(&m)
    }
}

/// LES CHAPITRES QUE TOUCHE UNE REVALIDATION DE `o`, lus champ par champ dans ce qui change de la saisie `avant` (celle de
/// la validation qu'elle remplace) a la sienne, par valeur, jamais en bloc (Leandre, 08/12/2026 : « si je modifie dans
/// novembre, ça devrait toucher que novembre », « il n'y a pas de question d'empreinte. Ça doit être structurel ») :
/// - un autre salarie ou un autre numero de contrat, c'est un autre engagement : tout est touche ;
/// - une borne du contrat qui change (`debut`, `fin`, que la carte de n'importe quel mois pose sur la carte de
///   l'engagement, `stock::poser_le_mois`) touche a partir du mois de la plus tot des deux, l'ancienne et la neuve,
///   jamais avant ;
/// - pour le reste, chaque chapitre `chapitres` se compare tel que chacune des deux saisies le dit (`Objet::vue`, ses
///   bornes otees) : un terme qui y change (le groupe `Terme`, la cle gardee `cadre`, la ligne du metier cree choisie,
///   `Saisie::metiers_crees`) touche ce mois et ceux d'apres, comme l'avenant qui le change ; un fait qui y change (ses
///   lignes, ses conges, sa fin...) touche ce mois seul.
///
/// `rouvert` : les chapitres que touche ce qui rouvre l'engagement (`rouvrir`). Sans saisie d'avant (une premiere validation, ou
/// une validation qui ne la garde pas), tout est touche. `catalogues` : celui de la compagnie, que lit la vue d'un mois.
fn chapitres_touches(o: &Objet, avant: Option<&stock::Saisie>, chapitres: &[Mois], rouvert: ChapitresTouches, catalogues: &R<Arc<droit::catalogue::Catalogues>>) -> R<ChapitresTouches> {
    let premier = o.premier_mois();
    let mut t = rouvert;
    let Some(avant) = avant else {
        t.depuis(premier);
        return Ok(t);
    };
    let (a, b) = (&avant.carte, o.carte());
    if a.salarie != b.salarie || a.numero != b.numero {
        t.depuis(premier);
    }
    for (x, y) in [(a.debut, b.debut), (a.fin, b.fin)] {
        if x != y {
            if let Some(m) = x.iter().chain(y.iter()).map(Jour::mois_civil).min() {
                t.depuis(m);
            }
        }
    }
    let ancien = o.d_apres_la_saisie(avant);
    let sans_bornes = |v: Option<Carte>| v.map(|c| Carte { debut: None, fin: None, ..c });
    let termes = |v: &Option<Carte>| v.as_ref().map(|c| (c.du_groupe(&[crate::saisie::Groupe::Terme]), c.cadre, c.metier_cree.clone()));
    for m in chapitres {
        let (x, y) = (sans_bornes(ancien.vue(*m, catalogues)?), sans_bornes(o.vue(*m, catalogues)?));
        if x == y {
            continue;
        }
        if termes(&x) != termes(&y) {
            t.depuis(*m);
        } else {
            t.seuls.insert(*m);
        }
    }
    Ok(t)
}

/// LES PAGES QUE LA VALIDATION DE `o` ECRIT, une par chapitre `chapitres`, dans l'ordre : un chapitre que la
/// revalidation ne touche pas (`touches`, `chapitres_touches`) et dont la page est ecrite (`anciennes` : celles de la
/// validation qu'elle remplace, quand celle-ci dit tout ce qu'un envoi emporte, `a_revalider`) la garde telle qu'elle est ;
/// un chapitre touche, ou dont la page n'est pas ecrite (ou l'est de son refus), se calcule, une fois. Chaque mois se
/// calcule sous la validation de `o` (`EnValidation`), ses mois d'avant tels qu'elle les ecrit. Un calcul qui refuse un
/// manque s'ecrit a la place de la page (`paies::Chapitre`) et ne ferme pas les autres chapitres ; sur un chapitre dont
/// les documents sont partis, la page partie reste dans la version d'avant (`nouvelle_version`), et son rectificatif
/// refuse tant que le chapitre l'est ; la page qui revient a la place d'un refus reprend les numeros de la page partie
/// (`numerotee`). Le compteur de conges d'une page gardee se relit des que celui ou les chiffres d'une page
/// d'avant changent, ou des le mois `compteur` (`le_compteur_suit`). `siens` : ce qui est parti de l'engagement.
fn paies_a_valider(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, chapitres: &[Mois], anciennes: &mut BTreeMap<Mois, crate::paies::Chapitre>, touches: &ChapitresTouches,
    compteur: Option<Mois>, siens: &[Depart],
) -> R<BTreeMap<Mois, crate::paies::Chapitre>> {
    use crate::paies::Chapitre;
    let mut paies = BTreeMap::new();
    let mut validation = EnValidation::ouverte(o.place, BTreeMap::new());
    // Le compteur de conges que la page d'avant tient pour celle-ci (`conges_avant`) a-t-il change ? Des `compteur`, un
    // autre engagement du salarie l'a change (`le_compteur_suit`).
    let mut compteur_change = false;
    for m in chapitres.iter().copied() {
        compteur_change |= compteur == Some(m);
        let sous = compagnie.sous(validation.clone());
        let ancienne = anciennes.get(&m).and_then(Chapitre::ecrite);
        let partis = documents_partis(siens, m).is_some();
        let mut relue = None;
        let c = match ancienne {
            None => {
                // Un refus ecrit a la place d'une page partie : celle-ci est dans la version d'avant.
                let partie = match partis && anciennes.contains_key(&m) {
                    true => crate::paies::ecrites(&ctx.racine, o, m)?.into_iter().rev().find(|p| p.bulletin.is_some() || p.rectifie.is_some()),
                    false => None,
                };
                let calcul = calculer(ctx, &sous, o, m).map(|p| match &partie {
                    Some(f) => numerotee(f, p, true),
                    None => p,
                });
                // Une page qui ne se lit plus se refait d'abord telle qu'elle etait ecrite (`Chapitre::page_refaite`), puis suit
                // le chemin de toute page : gardee, ou remplacee par la neuve si son chapitre est touche.
                match (anciennes.get(&m).and_then(Chapitre::illisible).cloned(), calcul) {
                    // Ce qui s'en lit contredit le calcul (une regle, une fiche a change depuis) : completer melangerait
                    // deux calculs. Rien de parti, ou le geste la recalcule : la neuve ; sinon elle attend telle quelle.
                    (Some(page), Ok(p)) => match Chapitre::page_refaite(&page, &p).filter(|f| chiffres_egaux(f, &p)) {
                        Some(f) => {
                            let c = Chapitre::Page(if touches.touche(m) { numerotee(&f, p, partis) } else { f.clone() });
                            relue = Some(Chapitre::Page(f));
                            c
                        }
                        None if touches.touche(m) || !siens.iter().any(|d| d.mois == Some(m)) => {
                            Chapitre::Page(PaieEcrite { rectifie: if partis { Chapitre::bulletin_de(&page) } else { None }, ..p })
                        }
                        None => Chapitre::du_calcul(Err(crate::paies::ne_se_refait_pas()), ctx.aujourdhui)?.gardant(&page),
                    },
                    (Some(page), Err(e)) => Chapitre::du_calcul(Err(e), ctx.aujourdhui)?.gardant(&page),
                    (None, calcul) => Chapitre::du_calcul(calcul, ctx.aujourdhui)?,
                }
            }
            Some(f) => {
                let refaite = match (touches.touche(m), compteur_change) {
                    (false, false) => Ok(None),
                    (false, true) => compteur_reporte(ctx, &sous, o, f, m),
                    (true, _) => calculer(ctx, &sous, o, m).map(Some),
                };
                match refaite {
                    Ok(None) => Chapitre::Page(f.clone()),
                    Ok(Some(p)) => Chapitre::Page(numerotee(f, p, partis)),
                    Err(e) => Chapitre::du_calcul(Err(e), ctx.aujourdhui)?,
                }
            }
        };
        // Ce que la page apporte au compteur de la suivante (son brut, ses conges pris, sa presence) est dans ses
        // chiffres : une page dont les chiffres changent fait relire le compteur de celle d'apres, comme son compteur.
        // Une page qui ne se lit plus, et que son calcul n'a pas refaite, reste telle quelle : celles d'apres aussi.
        compteur_change = match (relue.as_ref().and_then(Chapitre::ecrite).or(ancienne), c.ecrite()) {
            _ if c.illisible().is_some() => compteur_change,
            (Some(f), Some(p)) => f.conges != p.conges || f.conges_avant != p.conges_avant || !chiffres_egaux(f, p),
            _ => true,
        };
        validation = validation.avec(m, &c);
        paies.insert(m, c);
        anciennes.extend(relue.map(|f| (m, f)));
    }
    Ok(paies)
}

/// LA PAGE `p` QUI REMPLACE LA PAGE ECRITE `f` porte ses numeros : du meme bulletin (`meme_bulletin`), elle garde ceux de
/// `f` (le bulletin parti reste juste) ; changee alors que ses documents sont partis (`partis`), son bulletin sera un
/// rectificatif de celui qui est parti. Rien de parti, le numero du taux de prelevement compte aussi : la DSN le porte, et
/// celle qui est ecrite se refait quand le bulletin perd son numero (`routes::etapes`, `paie_changee_depuis_l_ecriture`).
fn numerotee(f: &PaieEcrite, mut p: PaieEcrite, partis: bool) -> PaieEcrite {
    if meme_bulletin(f, &p) && (partis || f.pas == p.pas) {
        garder_les_numeros(f, &mut p);
    } else if partis {
        if let Some(parti) = f.bulletin.clone().or_else(|| f.rectifie.clone()) {
            p.rectifie = Some(parti);
        }
    }
    p
}

/// LE COMPTEUR DE CONGES SUIT, D'UN CHAPITRE A L'AUTRE : la page ecrite `f` de `mois` de `o`, que la revalidation ne
/// touche pas, relit le compteur avant son mois (`conges::compteur_ecrit`, sous `compagnie`, la validation en cours, qui
/// tient la page d'avant telle qu'elle vient de s'ecrire) sur sa paie telle qu'elle est ecrite, sans la recalculer. Le
/// meme (un contrat sans compteur compris) : `None`, elle reste ; un autre : seul son compteur change, sauf si sa paie le
/// lit (l'indemnite des conges pris, C. trav. L3141-24, `conges::lignes_du_mois` ; l'indemnite compensatrice du solde,
/// L3141-28, `solde::solde_de_tout_compte`), qui se recalcule alors. Ses numeros se posent ensuite (`numerotee`).
fn compteur_reporte(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, f: &PaieEcrite, mois: Mois) -> R<Option<PaieEcrite>> {
    let au_mois = &ctx.du_mois(mois)?;
    let eng = crate::Engagement::de_sa_forme(&f.paie.engagement, crate::qui_de(&f.fiches.paie.fiche)?);
    let paie = relire::paie_sur_ses_fiches(au_mois, compagnie, eng, &f.paie, &f.fiches)?;
    let (conges, conges_avant) = crate::conges::compteur_ecrit(au_mois, compagnie, &paie, mois)?.unzip();
    if conges == f.conges && conges_avant == f.conges_avant {
        return Ok(None);
    }
    let finit = paie.engagement.contrat().fin().is_some_and(|j| j.mois_civil() == mois);
    if finit || !crate::conges::conges_pris_de_la_paie(au_mois.lu.catalogues()?, &paie)?.est_nul() {
        return calculer(ctx, compagnie, o, mois).map(Some);
    }
    Ok(Some(PaieEcrite { conges, conges_avant, bulletin: None, ce: None, rectifie: None, ..f.clone() }))
}

/// Une paie du meme bulletin que la paie partie `f` garde ses numeros : son bulletin, son premier N CE, le
/// bulletin qu'elle rectifie.
fn garder_les_numeros(f: &PaieEcrite, p: &mut PaieEcrite) {
    if f.bulletin.is_some() {
        p.bulletin = f.bulletin.clone();
    }
    if f.ce.is_some() {
        p.ce = f.ce;
    }
    if f.rectifie.is_some() {
        p.rectifie = f.rectifie.clone();
    }
}

/// CE QUE LE SALARIE APPORTE CHANGE APRES L'ECRITURE DE SES CHAPITRES (un imprevu saisi, ses indemnites corrigees, une
/// absence) : chaque engagement valide de `salarie` qui a un chapitre ecrit de `depuis` (le mois ou l'imprevu se range,
/// `imprevus::jour_de_rangement`) ou d'apres (une paie d'apres compte les arrets des douze mois qui la precedent), se
/// revalide (`valider_dans_le_brouillon`), dans son brouillon, sans rien comparer : on sait ce que le changement touche.
/// Ses chapitres de `depuis` et d'apres se recalculent (`chapitres_touches`), page ou refus ; ceux d'avant restent tels
/// qu'ils sont ecrits. Si un chiffre d'une paie partie change, l'engagement prend une version nouvelle, la version d'avant
/// garde ce qui est parti, et l'ecart suit le chemin de toute correction d'un mois parti (un bulletin rectificatif verse
/// avec une paie suivante ; la DSN du mois tant que l'annule-et-remplace est admis, sinon la DSN qui porte la
/// correction). Le mois parti ne se redepose pas. Un contrat repris d'un ancien logiciel qui continue ici se revalide
/// comme les autres : ses mois repris ne sont pas les siens (`Objet::importe_seul`), seuls ses mois payes ici se refont.
/// Rend les engagements dont un chapitre a change.
pub fn rouvrir(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, depuis: Mois, departs: &Departs) -> R<Vec<Valide>> {
    rouvrir_ses_chapitres(ctx, compagnie, salarie, departs, |_, _| Ok(ChapitresTouches { a_partir_de: Some(depuis), seuls: std::collections::BTreeSet::new() }))
}

/// DES TAUX DE PAS RECUS POUR `salarie` (`taux` : chacun, et les mois dont la paie peut le prendre, du premier au
/// dernier compris ; `None` : sans fin) : un chapitre ecrit d'un de ces mois se rouvre (`rouvrir`, sur ce mois seul) si
/// le prelevement de sa page n'est pas a ce taux (`droit::pas::Versement`, son taux et son type). Une page versee avant
/// que le taux vaille le garde, et la recalculer n'y change rien ; une page versee apres le prend : au meme taux, il n'y a
/// rien a refaire. Un taux renvoye a l'identique ne rouvre donc rien, et une reouverture qui a echoue se refait au
/// suivant, sa page portant encore l'ancien taux.
pub fn rouvrir_pour_des_taux(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, taux: &[(&droit::pas::TauxRecu, Mois, Option<Mois>)], departs: &Departs,
) -> R<Vec<Valide>> {
    let a_ce_taux = |v: &droit::pas::Versement, r: &droit::pas::TauxRecu| v.taux == r.taux && v.type_taux == r.r#type;
    rouvrir_ses_chapitres(ctx, compagnie, salarie, departs, |_, avant| {
        let seuls = avant
            .iter()
            .filter_map(|(m, c)| Some((*m, c.ecrite()?.pas.as_ref()?)))
            .filter(|(m, v)| taux.iter().any(|(r, debut, fin)| *m >= *debut && fin.is_none_or(|f| *m <= f) && !a_ce_taux(v, r)))
            .map(|(m, _)| m)
            .collect();
        Ok(ChapitresTouches { a_partir_de: None, seuls })
    })
}

/// UN CDI VALIDE QUI POURSUIT UN CDD DU MEME SALARIE : l'indemnite de fin de contrat n'est pas due « lorsque, a l'issue
/// d'un contrat de travail a duree determinee, les relations contractuelles de travail [ne] se poursuivent [pas] par un
/// contrat a duree indeterminee » (C. trav. L1243-8, `solde::cdi_a_l_issue`). Le CDD dont le terme precede le debut
/// `debut` du CDI de `salarie` sans jour de semaine entre eux (`solde::a_l_issue`) rouvre le chapitre du mois de son
/// terme, ou se paie la fin du contrat ; aucun autre.
fn rouvrir_le_cdd_qui_precede(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, debut: socle::date::Jour, departs: &Departs) -> R<Vec<Valide>> {
    rouvrir_ses_chapitres(ctx, compagnie, salarie, departs, |o, avant| {
        let mut seuls = std::collections::BTreeSet::new();
        let carte = o.carte();
        if let (Some(d), Some(fin)) = (carte.debut, carte.fin_lue()) {
            if !carte.nature_lue()?.duree_indeterminee && d < debut && fin < debut && crate::solde::a_l_issue(&fin)? >= debut && avant.contains_key(&fin.mois_civil()) {
                seuls.insert(fin.mois_civil());
            }
        }
        Ok(ChapitresTouches { a_partir_de: None, seuls })
    })
}

/// Chaque engagement valide de `salarie` (`rouvrir`) dont un chapitre ecrit est touche (`touches`, lu sur ses chapitres
/// ecrits) se revalide, ces chapitres-la recalcules ; une validation de l'ancienne forme (sans `chapitres_jusqu_a`) n'a
/// pas ecrit toutes ses pages : elle se revalide toujours, et s'ecrit dans la neuve.
fn rouvrir_ses_chapitres(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, departs: &Departs, touches: impl Fn(&Objet, &BTreeMap<Mois, crate::paies::Chapitre>) -> R<ChapitresTouches>,
) -> R<Vec<Valide>> {
    let brouillon = stock::Brouillon::au_besoin(&ctx.racine);
    let mut out = Vec::new();
    for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
        if !o.est_valide() || o.est_non_actif() || o.importe_seul() || o.carte().salarie.as_ref() != Some(salarie) {
            continue;
        }
        let avant = crate::paies::presentes(&ctx.racine, &o)?;
        let rouvert = touches(&o, &avant)?;
        // Une carte a refaire attend d'etre completee : tous ses chapitres se recalculent alors.
        if o.brut.a_refaire.as_ref().is_some_and(|a| a.validee) {
            continue;
        }
        if o.valide_par_chapitres() && !avant.iter().any(|(m, c)| rouvert.touche(*m) || c.illisible().is_some()) {
            continue;
        }
        let mois = o.premier_mois();
        let v = valider_dans_le_brouillon(ctx, compagnie, mois, tel_qu_il_est(ctx, &o, mois)?, departs, rouvert)?;
        if !memes_chiffres(&avant, &crate::paies::presentes(&ctx.racine, v.objet())?) {
            out.push(v);
        }
    }
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(out)
}

/// LES CHAPITRES REFUSES SE REESSAIENT quand la compagnie ecrit ce qui leur manquait peut-etre (une fiche, un taux
/// AT/MP) : les engagements valides de `salarie` (`None` : de tous) qui ont un chapitre ecrit refuse se rouvrent
/// (`rouvrir`) depuis le premier. Un salarie sans refus ne se calcule pas : changer un nom ne recalcule rien.
pub fn reessayer_les_refus(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: Option<&IdSalarie>, departs: &Departs) -> R<()> {
    let mut depuis: BTreeMap<IdSalarie, Mois> = BTreeMap::new();
    for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
        let Some(s) = o.carte().salarie.clone().filter(|s| o.est_valide() && !o.est_non_actif() && !o.importe_seul() && salarie.is_none_or(|x| x == s)) else { continue };
        if let Some((m, _)) = crate::paies::presentes(&ctx.racine, &o)?.into_iter().find(|(_, c)| c.ecrite().is_none()) {
            depuis.entry(s).and_modify(|d| *d = (*d).min(m)).or_insert(m);
        }
    }
    for (s, m) in depuis {
        // Ce qui refuse encore reste refuse sur la carte de ce salarie, et n'arrete ni les autres, ni la fiche qu'on enregistre.
        socle::echec::ou_son_refus(stock::Brouillon::tout_ou_rien(|| rouvrir(ctx, compagnie, &s, m, departs)))?.ok();
    }
    Ok(())
}

/// LES PAGES QUI NE SE LISENT PLUS SE REFONT depuis leur carte (Leandre, 22/12/2026 : « il y a une des payes qui est plus
/// lisible. On peut toujours la refaire ») : ce qui se lit d'une page y reste, le reste prend la valeur du calcul
/// (`paies_a_valider`) ; ni sa version ni ses numeros ne changent. Le fichier des apports de ces mois se reecrit. Chaque
/// salarie est une marche ; un second tour refait celle qui attendait la page d'un autre de ses contrats. Rend ce qui n'a
/// pas pu se refaire, son salarie nomme ; `None` : tout se lisait.
pub fn refaire_les_pages(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs) -> R<Option<Vec<Echec>>> {
    let mut mois = Vec::new();
    for m in crate::paies::mois_payes(&ctx.racine)? {
        if crate::paies::a_refaire(&ctx.racine, m)? {
            crate::paies::completer_les_apports(&ctx.racine, m)?;
            mois.push(m);
        }
    }
    let mut echecs = Vec::new();
    if mois.is_empty() {
        return Ok(None);
    }
    // Chaque page qui ne se lit plus : son salarie, et le refus ecrit a sa place.
    let illisibles = || -> R<Vec<(IdSalarie, Echec)>> {
        let mut out = Vec::new();
        for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
            let Some(s) = o.carte().salarie.as_ref() else { continue };
            for m in &mois {
                if let Some(Err(e)) = crate::paies::chapitre(&ctx.racine, &o, *m)?.filter(|c| c.illisible().is_some()).map(|c| c.page().cloned()) {
                    out.push((s.clone(), e.reformuler(|p| format!("{}, paie {} : {}", ctx.nomme(s), socle::texte::de(&m.libelle(Graphie::Accentuee)), p))));
                }
            }
        }
        Ok(out)
    };
    let mut restent = illisibles()?;
    for _ in 0..2 {
        echecs.clear();
        for s in restent.iter().map(|(s, _)| s.clone()).collect::<std::collections::BTreeSet<_>>() {
            if let Err(e) = rouvrir_ses_chapitres(ctx, compagnie, &s, departs, |_, _| Ok(ChapitresTouches::default())) {
                echecs.push(e.reformuler(|p| format!("{} : {}", ctx.nomme(&s), p)));
            }
        }
        restent = illisibles()?;
        if restent.is_empty() {
            break;
        }
    }
    echecs.extend(restent.into_iter().map(|(_, e)| e));
    Ok(Some(echecs))
}

/// CHAQUE PAGE ECRITE AVANT QUE SON APPORT A L'ANNEE S'ECRIVE AVEC ELLE le recoit, une fois, apres la mise a jour : sa paie
/// relue telle qu'elle est ecrite (`relire::paie_sur_ses_fiches`), sans la recalculer, en donne l'apport
/// (`annee::ApportALAnnee::de_la_paie`) ; puis le fichier des apports de chaque mois paye s'ecrit
/// (`paies::completer_les_apports`). Le tout dans un brouillon, ecrit a la fin. Une page qui ne se relit pas garde sa
/// forme et rend son refus, son salarie nomme : son mois dira `page_a_recalculer` a qui lit l'annee, et la marche suivante
/// (`rouvrir`) la recalcule si son mois n'est pas parti.
fn donner_leur_apport_aux_pages(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie) -> R<Vec<Echec>> {
    let brouillon = stock::Brouillon::ouvrir(&ctx.racine);
    let mut echecs = Vec::new();
    for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
        for (mois, c) in crate::paies::presentes(&ctx.racine, &o)? {
            let Some(f) = c.ecrite().filter(|f| f.annee.is_none()) else { continue };
            let apport = (|| {
                let au_mois = &ctx.du_mois(mois)?;
                let eng = crate::Engagement::de_sa_forme(&f.paie.engagement, crate::qui_de(&f.fiches.paie.fiche)?);
                let paie = relire::paie_sur_ses_fiches(au_mois, compagnie, eng, &f.paie, &f.fiches)?;
                crate::annee::ApportALAnnee::de_la_paie(&paie, contrat_intermittent(&o)?, &au_mois.lu.regles()?, None)
            })();
            match apport {
                Ok(a) => crate::paies::poser(&ctx.racine, &o, mois, Some(crate::paies::Chapitre::Page(PaieEcrite { annee: Some(a), ..f.clone() })))?,
                Err(e) => echecs.push(match o.carte().salarie.as_ref() {
                    Some(s) => e.reformuler(|p| format!("{} : {}", ctx.nomme(s), p)),
                    None => e,
                }),
            }
        }
    }
    for mois in crate::paies::mois_payes(&ctx.racine)? {
        crate::paies::completer_les_apports(&ctx.racine, mois)?;
    }
    brouillon.ecrire()?;
    Ok(echecs)
}

/// APRES UNE MISE A JOUR DU LOGICIEL, LE LIVRE SE ROUVRE UNE FOIS : ses regles ou son bareme ont pu changer, et une page
/// ecrite ne se recalcule jamais a la lecture. Pour chaque salarie, ses engagements valides se rouvrent (`rouvrir`) depuis
/// le premier mois dont les documents ne sont pas partis : le mois d'apres le dernier dont un bulletin ou une DSN est
/// parti, sinon son premier mois. Un chapitre parti ne bouge donc pas. Chaque salarie est une marche, dans son brouillon :
/// celui qui echoue n'ecrit rien, garde ses chapitres tels qu'ils sont (`page_a_recalculer` dit ceux qui n'ont pas de
/// page), et ne retient pas les autres. Avant, chaque page ecrite sans son apport a l'annee le recoit
/// (`donner_leur_apport_aux_pages`). Rend le refus de chacun qui a echoue, son salarie nomme : vide, le livre est rouvert.
pub fn apres_une_mise_a_jour(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs) -> R<Vec<Echec>> {
    let mut echecs = donner_leur_apport_aux_pages(ctx, compagnie)?;
    // Le classement des rubriques se refait aussi : une compagnie d'avant n'attend pas sa prochaine DSN pour l'avoir.
    if let Err(e) = crate::proposees::RubriquesDesPaies::classer(&ctx.lu) {
        echecs.push(e.reformuler(|p| format!("Classement des rubriques : {}", p)));
    }
    echecs.extend(rouvrir_ce_qui_n_est_pas_parti(ctx, compagnie, departs)?);
    Ok(echecs)
}

/// CE QUI N'EST PAS PARTI SE RECALCULE : chaque engagement valide de chaque salarie se rouvre (`rouvrir_depuis`) depuis le
/// premier mois dont ni le bulletin ni la DSN ne sont partis.
fn rouvrir_ce_qui_n_est_pas_parti(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs) -> R<Vec<Echec>> {
    let mut premiers: BTreeMap<IdSalarie, Mois> = BTreeMap::new();
    let mut partis: BTreeMap<IdSalarie, Mois> = BTreeMap::new();
    for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
        let Some(s) = o.carte().salarie.clone().filter(|_| o.est_valide() && !o.est_non_actif() && !o.importe_seul()) else { continue };
        let premier = o.premier_mois();
        premiers.entry(s.clone()).and_modify(|d| *d = (*d).min(premier)).or_insert(premier);
        if let Some(m) = ses_departs(&o, departs).iter().filter(|d| matches!(d.envoi, Envoi::Documents | Envoi::Dsn)).filter_map(|d| d.mois).max() {
            partis.entry(s).and_modify(|p| *p = (*p).max(m)).or_insert(m);
        }
    }
    let depuis = premiers.into_iter().map(|(s, premier)| {
        let depuis = match partis.get(&s) {
            Some(p) => premier.max(p.suivant()),
            None => premier,
        };
        (s, depuis)
    });
    rouvrir_depuis(ctx, compagnie, depuis, departs)
}

/// UN TAUX AT/MP QUI CHANGE a partir de `a_partir_de` (`None` : de tout temps) recalcule les paies ecrites a l'ancien, parties
/// ou non : un salarie dont une page ecrite d'un engagement valide applique un autre taux que `attendu` (celui de son
/// etablissement ce mois-la, tel que notifie ; aucun : rien ne le dit, la page reste) se rouvre (`rouvrir_depuis`) depuis
/// la premiere, avec tout ce qui suit (la reduction generale de l'annee compte ce taux dans son coefficient). Un mois
/// declare suit alors le chemin de toute correction : sa DSN se refait tant qu'elle se remplace, sinon la DSN suivante la
/// porte (fiche net-entreprises 863, l. 65-66 : les declarations deposees « avec le mauvais taux accident du travail [...]
/// devront être régularisées »). Un mois repris d'un ancien logiciel n'est pas d'ici. Rend le refus de chaque salarie dont
/// les paies restent a l'ancien taux, son nom dit : il n'arrete ni les autres, ni le taux qu'on inscrit.
pub fn rouvrir_a_l_ancien_taux_atmp(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, a_partir_de: Option<Mois>, attendu: impl Fn(Mois, &droit::fiche::SalarieDuContrat) -> R<Option<socle::grandeurs::Taux>>, departs: &Departs,
) -> R<Vec<Echec>> {
    // Le premier mois de `o` a l'ancien taux.
    let premier = |o: &Objet| -> R<Option<Mois>> {
        for (m, c) in crate::paies::presentes(&ctx.racine, o)? {
            if a_partir_de.is_some_and(|d| m < d) {
                continue;
            }
            let Some((f, applique)) = c.ecrite().and_then(|f| Some((f, crate::calcul::taux_atmp_des_lignes(&f.paie.lignes)?))) else { continue };
            let fiche = &f.fiches.paie;
            let Some(taux) = attendu(m, fiche)? else { continue };
            if droit::bareme::taux_atmp_du_statut(taux, fiche.champs.statut).au_pair(3) != applique {
                return Ok(Some(m));
            }
        }
        Ok(None)
    };
    let mut depuis: BTreeMap<IdSalarie, Mois> = BTreeMap::new();
    let mut echecs = Vec::new();
    for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
        let Some(s) = o.carte().salarie.clone().filter(|_| o.est_valide() && !o.est_non_actif() && !o.importe_seul()) else { continue };
        match premier(&o) {
            Ok(None) => {}
            Ok(Some(m)) => {
                depuis.entry(s).and_modify(|d| *d = (*d).min(m)).or_insert(m);
            }
            Err(e) => echecs.push(du_salarie(ctx, &s, e)),
        }
    }
    echecs.extend(rouvrir_depuis(ctx, compagnie, depuis, departs)?);
    Ok(echecs)
}

/// Le refus `e`, le nom de son salarie `s` devant.
fn du_salarie(ctx: &Contexte, s: &IdSalarie, e: Echec) -> Echec {
    let nom = ctx.nomme(s).to_string();
    match e.phrase.starts_with(&nom) {
        true => e,
        false => e.reformuler(|p| format!("{} : {}", nom, p)),
    }
}

/// Rouvre chaque salarie (`rouvrir`) depuis son mois `depuis`, chacun dans sa marche, ou, sous le brouillon d'un geste deja
/// ouvert (l'enregistrement d'une fiche), dans la sienne : celui qui refuse n'y laisse rien. Rend le refus de chacun, son
/// nom dit.
fn rouvrir_depuis(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, depuis: impl IntoIterator<Item = (IdSalarie, Mois)>, departs: &Departs) -> R<Vec<Echec>> {
    let mut echecs = Vec::new();
    for (s, depuis) in depuis {
        let brouillon = stock::Brouillon::au_besoin(&ctx.racine);
        match stock::Brouillon::tout_ou_rien(|| rouvrir(ctx, compagnie, &s, depuis, departs)) {
            Ok(_) => {
                if let Some(b) = brouillon {
                    b.ecrire()?;
                }
            }
            Err(e) => echecs.push(du_salarie(ctx, &s, e)),
        }
    }
    Ok(echecs)
}

/// L'engagement `o`, rouvert (`modifier`), est-il a revalider ? Sa saisie dit autre chose que sa validation mise de
/// cote, ou celle-ci ne dit pas tout ce qu'un envoi emporte (`a_revalider`), ou une de ses paies ne se lit plus. Faux pour un engagement qui n'a pas ete
/// rouvert.
pub fn a_revalider_rouvert(ctx: &Contexte, o: &Objet) -> R<bool> {
    Ok(o.brut.a_refaire.is_some() || une_page_ne_se_lit_plus(ctx, o)? || o.brut.precedente.as_ref().is_some_and(|p| p.saisie.as_ref() != Some(&saisie_de(o)) || a_revalider(ctx, o, stock::Version::Presente(p)).is_some()))
}

/// CE QUE LE PRESENT DE `v`, PUIS SA VERSION `passee`, DISENT DE CHAQUE MOIS que l'un des deux touche ; aucun quand
/// `passee` n'a pas de saisie.
fn vues_des_deux(ctx: &Contexte, v: &Valide, passee: stock::Version) -> R<Vec<(Mois, Option<Carte>, Option<Carte>)>> {
    let lu = &ctx.lu;
    let Some(saisie) = passee.saisie() else { return Ok(Vec::new()) };
    let ancien = v.objet.d_apres_la_saisie(saisie);
    // Les mois ou l'une des versions a une paie (`paies::mois_ecrits`), et ceux que l'une des saisies a touches.
    let mut mois: Vec<Mois> = crate::paies::mois_ecrits(&lu.racine, &v.objet)?.into_iter().chain(v.objet.mois_saisis()).chain(ancien.mois_saisis()).collect();
    mois.sort();
    mois.dedup();
    // L'emploi qu'un mois a ecrit et que l'autre lisait a la fiche ne se compare pas (`stock::Saisie::emploi_comparable`).
    let comparable = stock::Saisie::emploi_comparable(&v.objet.brut.saisie, saisie);
    mois.into_iter()
        .map(|m| {
            let (a, b) = (v.objet.vue(m, &lu.catalogues)?, ancien.vue(m, &lu.catalogues)?);
            Ok(if comparable { (m, a, b) } else { (m, a.map(|c| c.sans_l_emploi()), b.map(|c| c.sans_l_emploi())) })
        })
        .collect()
}

/// LES MOIS OU LE CONTRAT CHANGE entre la version `passee` d'un engagement valide (sa saisie gardee) et son present, dans
/// l'ordre : ceux dont les clauses (`CLAUSES`) se font signer autrement (`carte_ramenee`), ou dont une remuneration promise
/// baisse (`remuneration_baissee`) ; aucun, le premier ou elles different, ce qu'on ajoute compris (un repas). C'est du
/// premier dont le texte change que l'avenant prend effet (R1221-40 : « au plus tard a la date de prise d'effet de cette
/// modification », `atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 856). Vide : aucun mois ne change.
pub fn mois_qui_changent(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, passee: stock::Version) -> R<Vec<Mois>> {
    let lu = &ctx.lu;
    let Some(presente) = v.objet.brut.valide.as_ref().map(stock::Version::Presente) else { return Ok(Vec::new()) };
    let regles = lu.regles();
    let mensuel = v.objet.mensuel()?;
    let (mut se_signent, mut le_premier) = (Vec::new(), None);
    for (m, a, b) in vues_des_deux(ctx, v, passee)? {
        let se_signe = match (&a, &b) {
            (Some(a), Some(b)) => {
                let signee = carte_a_signer(ctx, b)?;
                clauses_de(&carte_ramenee(ctx, compagnie, &v.objet, (passee, presente), m, &carte_a_signer(ctx, a)?, &signee)?, mensuel) != clauses_de(&signee, mensuel)
            }
            (a, b) => a.is_some() != b.is_some(),
        };
        // Ou une remuneration promise baisse ce mois-la : c'est ce mois que l'avenant dit.
        if se_signe || (!mensuel && remuneration_baissee(&totaux_des_remunerations(&v.objet, lu, passee, presente, &[m])?)) {
            se_signent.push(m);
        }
        let vu = |x: &Option<Carte>| -> R<Option<Carte>> { x.as_ref().map(|c| carte_du_contrat(&regles, c).map(|c| clauses_de(&c, mensuel))).transpose() };
        if le_premier.is_none() && vu(&a)? != vu(&b)? {
            le_premier = Some(m);
        }
    }
    Ok(if se_signent.is_empty() { le_premier.into_iter().collect() } else { se_signent })
}

/// LE JOUR OU PREND EFFET LA MODIFICATION qu'un avenant dit (R. 1221-40), de la version `depuis` du papier signe au
/// present : le premier jour qui change. C'est la premiere des deux dates quand le debut change ou que la fin avance ;
/// quand elle recule, le premier jour ajoute, ou le lendemain de l'ancienne fin d'un contrat paye au mois ; le premier jour
/// qui se fait signer et n'est plus paye pareil, ou dont un frais ou une prime promis baisse ; pour un autre terme (le
/// metier, le salaire), la date que la saisie lui donne, sinon le premier jour du premier mois ou il change. `None` : un
/// contrat signe hors du logiciel, le premier terme date a faire signer (`premier_terme_a_signer`).
pub fn effet_de_l_avenant(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, depuis: Option<VersionDeLEngagement>) -> R<Jour> {
    let debut = v.objet.carte().debut_lu().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
    let mensuel = v.objet.mensuel()?;
    let Some(presente) = v.objet.brut.valide.as_ref().map(stock::Version::Presente) else { return Ok(debut) };
    let Some(depuis) = depuis else {
        return Ok(match premier_terme_a_signer(ctx, compagnie, &v.objet, presente, mensuel)? {
            Some(jour) => jour,
            None => debut,
        });
    };
    let passee = version_du_papier(v, depuis)?;
    let Some(signee) = passee.saisie() else { return Ok(debut) };
    let la_premiere = |a: Option<Jour>, b: Option<Jour>| a.zip(b).filter(|(a, b)| a != b).map(|(a, b)| a.min(b));
    let (fin, fin_signee) = (v.objet.carte().fin_lue(), signee.carte.fin_lue());
    let prolonge = fin.zip(fin_signee).filter(|(a, b)| a > b).map(|(_, b)| b.apres(socle::date::Duree::jours(1))).transpose()?;
    let avancee = if prolonge.is_some() { None } else { la_premiere(fin, fin_signee) };
    let bornes = [la_premiere(Some(debut), signee.carte.debut_lu()), avancee];
    let mut dans_un_mois = None;
    for (m, a, b) in vues_des_deux(ctx, v, passee)? {
        dans_un_mois = match (&a, &b) {
            (Some(a), Some(b)) => jour_qui_change(ctx, compagnie, v, (passee, presente), m, debut, a, b)?,
            // Un mois que l'une des deux seule touche : ses jours, tous.
            (Some(c), None) | (None, Some(c)) if !mensuel => premier_jour_different(carte_a_signer(ctx, c)?.lignes(), &[]),
            _ => None,
        };
        if dans_un_mois.is_some() {
            break;
        }
    }
    // Les jours ajoutes apres l'ancienne fin se lisent deja dans leur mois, sauf d'un contrat paye au mois.
    let suite = prolonge.filter(|_| mensuel || dans_un_mois.is_none());
    Ok(match bornes.into_iter().chain([dans_un_mois, suite]).flatten().min() {
        Some(jour) => jour,
        None => debut,
    })
}

/// LE PREMIER JOUR QUI CHANGE dans `mois`, entre ce que la version signee en dit (`b`) et le present (`a`), hors du debut
/// et de la fin du contrat (`effet_de_l_avenant`). `None` : rien n'y change qui se fasse signer.
fn jour_qui_change(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, (passee, presente): (stock::Version, stock::Version), mois: Mois, debut: Jour, a: &Carte, b: &Carte) -> R<Option<Jour>> {
    let mensuel = v.objet.mensuel()?;
    let signee = carte_a_signer(ctx, b)?;
    let ramenee = carte_ramenee(ctx, compagnie, &v.objet, (passee, presente), mois, &carte_a_signer(ctx, a)?, &signee)?;
    let termes = |c: &Carte| {
        let mut c = clauses_de(c, true);
        for k in [Champ::Debut, Champ::Fin] {
            c.ote(k);
        }
        c
    };
    if termes(&ramenee) != termes(&signee) {
        // Les termes que la saisie date dans ce mois et que le papier signe ne disait pas ainsi.
        let (du_signe, du_present) = (passee.saisie().map(|s| s.avenants.as_slice()), &v.objet.brut.saisie.avenants);
        let dates = du_present.iter().filter(|x| x.depuis.mois_civil() == mois && !du_signe.is_some_and(|s| s.contains(x))).map(|x| x.depuis);
        return Ok(Some(match dates.min() {
            Some(jour) => jour,
            None => debut.max(mois.premier_jour()),
        }));
    }
    if mensuel {
        return Ok(None);
    }
    let signe = premier_jour_different(ramenee.lignes(), signee.lignes());
    // Une remuneration baisse sans qu'aucun jour dise laquelle (une ligne sans date, un recalcul) : tout le mois.
    let baisse = remuneration_baissee(&totaux_des_remunerations(&v.objet, &ctx.lu, passee, presente, &[mois])?).then(|| match premier_jour_en_moins(a.lignes(), b.lignes()) {
        Some(jour) => jour,
        None => debut.max(mois.premier_jour()),
    });
    Ok(signe.into_iter().chain(baisse).min())
}

/// Les jours de ces lignes, dates et planning, dans l'ordre.
fn jours_des<'a>(lignes: impl IntoIterator<Item = &'a crate::LignePaie>) -> std::collections::BTreeSet<Jour> {
    lignes.into_iter().flat_map(|l| l.dates().iter().chain(l.planning())).map(|d| d.jour()).collect()
}

/// Le premier jour que deux suites de lignes ne paient pas pareil.
fn premier_jour_different(a: &[crate::LignePaie], b: &[crate::LignePaie]) -> Option<Jour> {
    let (a, b) = (crate::LignePaie::convenues(a), crate::LignePaie::convenues(b));
    jours_des(a.iter().chain(&b)).into_iter().find(|j| !a.iter().filter_map(|l| l.du_jour(*j)).eq(b.iter().filter_map(|l| l.du_jour(*j))))
}

/// Le premier jour ou une ligne signee (`b`) n'est plus au present (`a`), ou y est moins payee.
fn premier_jour_en_moins(a: &[crate::LignePaie], b: &[crate::LignePaie]) -> Option<Jour> {
    let tenue = |j: Jour, l: &crate::LignePaie| {
        let Some(promis) = l.du_jour(j) else { return true };
        a.iter().filter_map(|x| x.du_jour(j)).any(|x| x.tient(&promis))
    };
    jours_des(b).into_iter().find(|j| !b.iter().all(|l| tenue(*j, l)))
}

/// « MODIFIER… » : l'engagement repasse en saisie. Sa validation se garde (`precedente`) pour la suivante ; son
/// brouillon (`stock::Ecrit::brouillon`) s'en va : c'est la carte qu'il prend.
pub fn modifier(ctx: &Contexte, mut o: Objet) -> R<EnSaisie> {
    if let Some(v) = o.brut_mut().valide.take() {
        o.brut_mut().brouillon = None;
        o.brut_mut().precedente = Some(v);
        stock::ecrire_a_sa_place(ctx, &mut o)?;
    }
    Ok(EnSaisie { objet: o })
}

// ------------------------------------------------------------------ supprimer, ou ne plus etre actif

/// CE QUI EST PARTI de l'engagement `o`, dit par sorte (« le contrat », « la DPAE », « la DSN »), chaque sorte une fois,
/// sans son mois : ce que la couche des envois dit (`departs`), et une version gardee parce qu'un envoi l'avait emportee.
/// Vide : rien n'est parti, il se supprime.
pub fn ce_qui_est_parti(o: &Objet, departs: &Departs) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for sorte in ses_departs(o, departs).iter().map(crate::versions::sorte_du_depart) {
        if !out.contains(&sorte) {
            out.push(sorte);
        }
    }
    if out.is_empty() && !o.brut.versions.is_empty() {
        out.push("une version qu'un envoi a emportée");
    }
    out
}

/// SUPPRIMER L'ENGAGEMENT `o` (celui qu'une carte montre, en saisie ou valide) : tant que rien n'est parti de lui
/// (`ce_qui_est_parti` vide), il s'efface, meme valide, et rend son numero (`numeros` : le suivant se tire de ce que portent les
/// engagements et ce qui est parti). Refus des qu'un envoi est parti : il ne se supprime plus, il peut ne plus etre
/// actif (`desactiver`) ; rien n'est ecrit.
pub fn supprimer(ctx: &Contexte, o: &Objet, departs: &Departs) -> R<()> {
    let partis = ce_qui_est_parti(o, departs);
    if !partis.is_empty() {
        return Err(socle::refus!(
            "{} : déjà parti : {}. Rendu non actif, il ne compte plus en paie ni en déclaration, et il ne se rouvre pas.",
            qui_de(ctx, o),
            partis.join(", "),
        ));
    }
    crate::paies::effacer(&ctx.racine, o)?;
    stock::effacer(&ctx.racine, o)?;
    Ok(())
}

/// Un engagement qui n'est plus actif (`stock::NON_ACTIF`) : il garde ses versions, ne se calcule plus, n'entre dans
/// aucun document ni aucune declaration ; il se lit.
#[derive(Debug, Clone)]
pub struct NonActif {
    objet: Objet,
    le: Moment,
    version: VersionDeLEngagement,
}

impl NonActif {
    /// L'engagement non actif `o`, tel qu'il est ecrit ; `None` s'il est actif.
    pub fn de(objet: Objet) -> Option<NonActif> {
        let na = objet.brut.non_actif.clone()?;
        Some(NonActif { objet, le: na.le, version: na.version })
    }

    /// Sa version : celle qui suit la derniere validee. Son present est : rien de paye ; une correction qui le declare
    /// part sur elle.
    pub fn version(&self) -> VersionDeLEngagement {
        self.version
    }

    pub fn objet(&self) -> &Objet {
        &self.objet
    }

    /// Depuis quand.
    pub fn le(&self) -> Moment {
        self.le
    }

    /// CE QUE SA DESACTIVATION REND FAUX, tire de ce qui est parti (`departs`) comparé a son present, qui est : rien.
    /// Chaque mois que la derniere DSN qui l'a declare a declare sur une autre version que la sienne est a corriger
    /// (`Dsn`) : la couche des declarations dit comment (l'annule-et-remplace du mois qui ne le porte plus, ou la
    /// correction qui annule ce qui a ete declare). Un contrat, des documents, un signalement partis ne demandent rien.
    /// Une DPAE partie non plus : aucun texte ne l'annule, une DPAE se corrige par une nouvelle declaration (fiche
    /// net-entreprises 3300, `atelier/reference/sources/net-entreprises-base-connaissances/
    /// net-entreprises-fiche3300-dpae-en-dsn-20261015.txt`, l. 451 ; guide de l'API DPAE,
    /// `atelier/reference/norme-dpae/5491-API-DPAE-Fonctionnement.pdf`, p. 3 : pas d'annule-et-remplace).
    pub fn a_refaire(&self, departs: &Departs) -> Vec<ARefaire> {
        let siens = ses_departs(&self.objet, departs);
        let mut out = Vec::new();
        let mut mois: BTreeMap<Mois, VersionDeLEngagement> = BTreeMap::new();
        for d in siens.iter().filter(|d| d.envoi == Envoi::Dsn) {
            if let Some(m) = d.mois {
                mois.insert(m, d.version);
            }
        }
        out.extend(mois.into_iter().filter(|(_, depuis)| *depuis != self.version).map(|(mois, depuis)| ARefaire::Dsn { mois, depuis }));
        out
    }

    /// Sa DPAE est partie.
    pub fn dpae_partie(&self, departs: &Departs) -> bool {
        ses_departs(&self.objet, departs).iter().any(|d| d.envoi == Envoi::Dpae)
    }

    /// LA CORRECTION de `mois` que la DSN de `porteur` doit porter pour lui : ce qui a ete declare pour ce mois par les
    /// DSN anterieures a `porteur` (`paies_declarees`), quand la derniere ne l'a pas declare non actif ; `None` sinon.
    /// Une valeur a saisir de nouveau la refuse, comme `correction_due` et pour la meme raison.
    pub fn correction_due(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs, mois: Mois, porteur: Mois) -> R<Option<Vec<Declaree>>> {
        if !self.correction_est_due(ctx, departs, mois, porteur)? {
            return Ok(None);
        }
        exiger_lisible_pour(ctx, &self.objet)?;
        paies_declarees(ctx, compagnie, &self.objet, departs, mois, Some(porteur)).map(Some)
    }

    /// Sa correction est-elle due (`correction_due`) ? La decision seule : les paies declarees ne se relisent pas.
    pub fn correction_est_due(&self, ctx: &Contexte, departs: &Departs, mois: Mois, porteur: Mois) -> R<bool> {
        Ok(versions_declarees(ctx, &self.objet, departs, mois, Some(porteur))?.last().is_some_and(|(_, v)| *v != self.version))
    }
}

/// « NE PLUS ETRE ACTIF » : l'engagement `o`, dont quelque chose est parti, garde sa validation parmi ses versions
/// (datee du `le` de la desactivation) et devient non actif. Refus quand rien n'est parti : il se supprime
/// (`supprimer`) ; rien n'est ecrit.
pub fn desactiver(ctx: &Contexte, mut o: Objet, departs: &Departs) -> R<NonActif> {
    let racine = &ctx.racine;
    if ce_qui_est_parti(&o, departs).is_empty() {
        return Err(socle::refus!("{} : rien n'est parti de cet engagement ; il se supprime, il ne devient pas non actif. Rien n'est écrit.", qui_de(ctx, &o)));
    }
    let le = maintenant();
    // La validation presente : la derniere version, gardee telle quelle.
    let derniere = o.brut_mut().valide.take();
    // Sans validation, plus rien ne l'ecrit ni ne l'efface : son brouillon part avec elle.
    o.brut_mut().brouillon = None;
    // Sa version suit la derniere validee : son present, rien de paye, est une version de plus.
    let version = match o.brut.versions.iter().map(|v| v.version).chain(derniere.as_ref().and_then(|v| v.version)).max() {
        Some(v) => v.suivante(),
        None => VersionDeLEngagement::premiere(),
    };
    if let Some((v, n)) = derniere.and_then(|v| Some((v.clone(), v.version?))) {
        crate::paies::garder_la_version(racine, &o, n, &BTreeMap::new())?;
        let (saisie, illisible) = sa_saisie_gardee(&o, &v);
        o.brut_mut().versions.push(stock::VersionPassee { version: n, valide_le: v.le, remplacee_le: le.clone(), saisie, illisible });
    }
    o.brut_mut().a_refaire = None;
    // Rien de paye : il n'a plus de paie presente.
    for m in crate::paies::mois_ecrits(racine, &o)? {
        crate::paies::poser(racine, &o, m, None)?;
    }
    o.brut_mut().non_actif = Some(stock::NonActif { le, version });
    stock::ecrire_a_sa_place(ctx, &mut o)?;
    NonActif::de(o).ok_or_else(|| socle::refus!("désactivation illisible"))
}

/// LES ENGAGEMENTS NON ACTIFS QUE `mois` MONTRERAIT, tels qu'ils sont ecrits, chacun lu ou refuse pour lui seul
/// (`stock::Stock::non_actifs_du_mois`) : ce que l'ecran du mois montre.
pub fn non_actifs_lus_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<Result<NonActif, stock::CarteRefusee>>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.non_actifs_du_mois(mois)?.into_iter().filter_map(|x| x.map(NonActif::de).transpose()).collect())
}

/// Les engagements non actifs que `mois` montrerait, tous lus (`non_actifs_lus_du_mois`) : ce qui les declare ou les
/// annule en a besoin de chacun. Refus : l'un ne se lit pas, nomme.
pub fn non_actifs_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<NonActif>> {
    non_actifs_lus_du_mois(ctx, mois)?.into_iter().map(|x| x.map_err(|c| c.refus_pour(&ctx.lu, mois))).collect()
}

// ------------------------------------------------------------------ ce qui est a refaire

/// Ce que dit le contrat, dans la saisie d'un engagement : ses parties, son objet, ses dates, sa remuneration, sa nature
/// et son emploi, sa periode d'essai, la personne qu'il remplace et ses clauses particulieres. INFERENCE : la liste suit
/// les marqueurs du modele de contrat (`donnees/modeles/` : `contrat.periode_essai`, `contrat.personne_remplacee`,
/// `contrat.clauses_particulieres` compris) ; les lignes d'un contrat paye au mois se composent chaque mois et ne sont
/// pas des clauses.
pub(crate) const CLAUSES: [Champ; 25] = [
    Champ::Salarie, Champ::Spectacle, Champ::Debut, Champ::Fin, Champ::Numero, Champ::Lignes, Champ::Lieu, Champ::Nature,
    Champ::MotifRecours, Champ::AnneeDApprentissage, Champ::DiplomePrepare, Champ::FinDApprentissage, Champ::FinDeProfessionnalisation, Champ::BacPro, Champ::QuotiteContrat, Champ::QuotiteReference, Champ::ModaliteTempsTravail, Champ::SalaireMensuel, Champ::GratificationHoraire,
    Champ::Emploi, Champ::Metier, Champ::Statut, Champ::PeriodeEssaiJours, Champ::PersonneRemplacee, Champ::ClausesParticulieres,
];

/// LA CARTE TELLE QUE LE CONTRAT LA VOIT : sans les lignes d'une rubrique qui ne change pas le contrat
/// (`droit::catalogue::ne_change_pas_le_contrat`), que la paie de la periode porte sans avenant.
fn carte_du_contrat(regles: &R<droit::catalogue::Regles>, c: &Carte) -> R<Carte> {
    let mut out = c.clone();
    if let Some(lignes) = &c.lignes {
        let mut gardees = Vec::with_capacity(lignes.len());
        for l in lignes {
            if l.change_le_contrat(regles.as_ref().map_err(Clone::clone)?)? {
                gardees.push(l.clone());
            }
        }
        out.lignes = Some(gardees);
    }
    Ok(out)
}

/// CE QUI SE FAIT SIGNER QUAND ON L'AJOUTE, ligne par ligne : le travail et son salaire, un avantage en nature. Pas un
/// frais (Cass. soc., 11 janvier 2017, n° 15-23.341 : « un remboursement de frais et non un complément de salaire »), ni
/// une prime que la compagnie donne en plus (INFERENCE de Cass. soc., 20 octobre 1982, n° 80-41.143 : celle qui n'a pas
/// « un caractère fixe et obligatoire » n'est pas due, et le contrat ne la promettait pas ;
/// `atelier/reference/sources/cassation-avenant/`), ni une indemnite de fin de contrat, un acompte ou une mention, qui
/// disent ce qui arrive et que la loi regle, ni ce que la livraison range hors du contrat
/// (`droit::catalogue::ne_change_pas_le_contrat`). Ce que le contrat en a promis se compare par ses montants
/// (`remuneration_baissee`) : le baisser ou le retirer se fait signer.
fn se_signe_en_l_ajoutant(ctx: &Contexte, l: &crate::LignePaie) -> R<bool> {
    use droit::catalogue::NatureDeRubrique as N;
    Ok(match ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?.nature {
        N::Frais | N::Prime | N::Indemnite | N::Retenue | N::Mention => false,
        N::Salaire | N::AvantageNature | N::Absence => l.change_le_contrat(&ctx.lu.regles()?)?,
    })
}

/// La carte, de ses lignes les seules qui se font signer quand on les ajoute (`se_signe_en_l_ajoutant`) ; aucune : elle
/// n'en dit pas.
fn carte_a_signer(ctx: &Contexte, c: &Carte) -> R<Carte> {
    let mut gardees = Vec::new();
    for l in c.lignes() {
        if se_signe_en_l_ajoutant(ctx, l)? {
            gardees.push(l.clone());
        }
    }
    Ok(Carte { lignes: (!gardees.is_empty()).then_some(gardees), ..c.clone() })
}

/// La saisie, ses cartes telles qu'elles se font signer (`carte_a_signer`) : celle de son premier mois et les faits de
/// chaque mois ; ses avenants ne datent que des termes (`saisie::Groupe::Terme`), jamais des lignes, un fait.
fn saisie_a_signer(ctx: &Contexte, s: &stock::Saisie) -> R<stock::Saisie> {
    let mut faits = BTreeMap::new();
    for (m, f) in &s.faits {
        faits.insert(*m, carte_a_signer(ctx, f)?);
    }
    Ok(stock::Saisie { carte: carte_a_signer(ctx, &s.carte)?, avenants: s.avenants.clone(), faits, metiers_crees: s.metiers_crees.clone() })
}

/// DEUX SAISIES DU MEME ENGAGEMENT, CHAQUE MOIS DIT DES DEUX COTES : un mois d'apres le premier, qu'une seule a ouvert, se
/// lit dans l'autre sur le planning du premier mois (`Objet::vue`), ou ses jours etaient deja convenus. Ouvrir la carte de
/// ce mois pour y ajouter un repas ne change ainsi que le repas. Un contrat paye au mois ne compare pas ses lignes.
fn mois_a_mois(ctx: &Contexte, o: &Objet, a: Option<&stock::Saisie>, b: Option<&stock::Saisie>, mensuel: bool) -> R<(Option<stock::Saisie>, Option<stock::Saisie>)> {
    let (Some(a), Some(b), false) = (a, b, mensuel) else { return Ok((a.cloned(), b.cloned())) };
    let completee = |s: &stock::Saisie, autre: &stock::Saisie| -> R<stock::Saisie> {
        let elle = o.d_apres_la_saisie(s);
        let mut out = s.clone();
        for m in autre.faits.keys().filter(|m| !s.faits.contains_key(m)) {
            if let Some(vue) = elle.vue(*m, &ctx.lu.catalogues)? {
                out.faits.insert(*m, Carte { lignes: vue.lignes, ..Carte::default() });
            }
        }
        Ok(out)
    };
    Ok((Some(completee(a, b)?), Some(completee(b, a)?)))
}

/// CE QU'UN MOIS DE LA VERSION `version` (apres celle du papier, `du_papier`) DIT DE PLUS QUE LE PAPIER SIGNE SANS QU'IL FAILLE LE FAIRE SIGNER, ramene a ce
/// que le papier disait (`signee`) ; tout le reste demeure tel qu'il est, et se compare :
/// - des heures en plus un jour deja convenu, au meme taux (`LignePaie::ramenee_a_ses_heures`) : l'employeur peut en
///   demander (C. trav. L. 3121-28, L. 3123-28), et le contrat le dit deja (R. 1221-34, 12°) ;
/// - un taux que la carte laissait vide et qu'elle dit maintenant tel que la paie le prenait deja, ou l'inverse (`taux_pris`) ;
/// - un taux ou un salaire du mois monte jusqu'au minimum de la convention ou de la loi, et pas au-dela
///   (`au_minimum`) : R. 1221-40 dispense de l'ecrire quand « la modification […] résulte exclusivement d'un changement
///   des dispositions législatives et réglementaires ou des stipulations conventionnelles en vigueur »
///   (`atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 857).
fn carte_ramenee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, (du_papier, version): (stock::Version, stock::Version), mois: Mois, carte: &Carte, signee: &Carte) -> R<Carte> {
    let mut out = carte.clone();
    // Jour par jour : comment la carte est remplie (une ligne ou deux, dans quel ordre) ne compte pas.
    let (dites, signees) = (crate::LignePaie::chaque_jour(carte.lignes()), crate::LignePaie::chaque_jour(signee.lignes()));
    if dites.len() == signees.len() {
        // Un taux se compare une fois, pas a chacun de ses jours : la meme ligne, aux memes heures, des deux cotes.
        let sans_jour = |l: &crate::LignePaie| {
            let heures = l.dates().iter().chain(l.planning()).next().and_then(|d| d.heures());
            (l.avec_les_jours(Vec::new(), Vec::new()).sans_quantite(), heures)
        };
        let mut connus = Vec::new();
        let mut lignes = Vec::with_capacity(dites.len());
        for (l, s) in dites.iter().zip(&signees) {
            let mut ramenee = l.ramenee_a_ses_heures(s);
            if l.taux_saisi() != s.taux_saisi() {
                let deux = (sans_jour(l), sans_jour(s));
                let connu = connus.iter().find(|(x, _)| *x == deux).map(|(_, tenu)| *tenu);
                let tenu = match connu {
                    Some(t) => t,
                    None => match (taux_pris(ctx, compagnie, o, version, mois, l)?, taux_pris(ctx, compagnie, o, du_papier, mois, s)?) {
                        (Some(neuf), Some(ancien)) => neuf == ancien || (neuf > ancien && au_minimum(ctx, compagnie, o, version, mois, &|p| ligne_de_la_paie(p, l))?),
                        _ => false,
                    },
                };
                if connu.is_none() {
                    connus.push((deux, tenu));
                }
                if let (true, Some(case), Some(signe)) = (tenu, ramenee.taux_saisi_mut(), s.taux_saisi()) {
                    *case = signe;
                }
            }
            lignes.push(ramenee);
        }
        if lignes != dites {
            out.lignes = Some(lignes);
        }
    }
    if let (Some(neuf), Some(ancien)) = (carte.salaire_mensuel, signee.salaire_mensuel) {
        if neuf > ancien && salaire_au_minimum(ctx, compagnie, o, version, mois, neuf)? {
            out.salaire_mensuel = Some(ancien);
        }
    }
    Ok(out)
}

/// La saisie de `version` (`dite`, telle qu'elle se fait signer) ramenee a celle du papier signe, mois par mois
/// (`carte_ramenee`) ; un salaire date qui ne fait que monter au minimum n'est pas un terme de plus.
fn saisie_ramenee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, (du_papier, version): (stock::Version, stock::Version), dite: &stock::Saisie, signee: &stock::Saisie) -> R<stock::Saisie> {
    let carte = carte_ramenee(ctx, compagnie, o, (du_papier, version), o.d_apres_la_saisie(dite).premier_mois(), &dite.carte, &signee.carte)?;
    let mut faits = BTreeMap::new();
    for (m, f) in &dite.faits {
        let ramene = match signee.faits.get(m) {
            Some(s) => carte_ramenee(ctx, compagnie, o, (du_papier, version), *m, f, s)?,
            None => f.clone(),
        };
        faits.insert(*m, ramene);
    }
    let mut avenants = Vec::with_capacity(dite.avenants.len());
    let mut avant = dite.carte.salaire_mensuel;
    for a in &dite.avenants {
        let salaire = a.termes.salaire_mensuel;
        let salaire_seul = {
            let mut reste = clauses_de(&a.termes, true);
            reste.ote(Champ::SalaireMensuel);
            reste.muette() && !a.retires.iter().any(|c| CLAUSES.contains(c))
        };
        let suit_le_minimum = match (salaire, avant) {
            (Some(neuf), Some(ancien)) if salaire_seul && neuf > ancien && !signee.avenants.contains(a) => salaire_au_minimum(ctx, compagnie, o, version, a.depuis.mois_civil(), neuf)?,
            _ => false,
        };
        if !suit_le_minimum {
            avenants.push(a.clone());
        }
        avant = salaire.or(avant);
    }
    Ok(stock::Saisie { carte, avenants, faits, metiers_crees: dite.metiers_crees.clone() })
}

/// La ligne de la paie `p` qui paie ce que dit `l` (un jour d'une carte, `LignePaie::chaque_jour`) : la meme rubrique, le
/// meme taux (quand la carte le dit), et ses jours.
fn ligne_de_la_paie(p: &Paie, l: &crate::LignePaie) -> Option<usize> {
    let siens = l.jours();
    crate::minima::saisies_de(p).iter().position(|x| x.is_some_and(|x| x.rubrique() == l.rubrique() && (l.taux_saisi() == Some(None) || x.taux_saisi() == l.taux_saisi()) && siens.iter().all(|j| x.jours().contains(j))))
}

/// LE TAUX QUE LA PAIE DE `mois` DE LA VERSION `version` PREND POUR `l` (un jour d'une carte) : celui que la carte dit, ou
/// celui de la convention quand elle le laisse vide. `None` : il ne se lit pas.
fn taux_pris(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois, l: &crate::LignePaie) -> R<Option<socle::grandeurs::MontantUnitaire>> {
    if let Some(Some(dit)) = l.taux_saisi() {
        return Ok(Some(dit));
    }
    let Some(Some(paie)) = socle::echec::de_cote(paie_ecrite_relue(ctx, compagnie, o, version, mois))? else { return Ok(None) };
    Ok(ligne_de_la_paie(&paie, l).and_then(|i| paie.remuneration[i].paiement.taux().par_unite()))
}

/// Le salaire du mois `salaire`, tel que la paie de `mois` le paie, ne depasse-t-il pas le minimum (`au_minimum`) ?
fn salaire_au_minimum(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois, salaire: socle::grandeurs::MontantUnitaire) -> R<bool> {
    let regles = ctx.lu.regles()?;
    au_minimum(ctx, compagnie, o, version, mois, &|p| {
        p.remuneration.iter().position(|l| regles.de(&l.code) == crate::conges::MOIS_PAYE && l.paiement.taux().par_unite() == Some(salaire))
    })
}

/// LA LIGNE `laquelle` DE LA PAIE DE `mois` DE LA VERSION `version` PAIE-T-ELLE LE MINIMUM, ET PAS PLUS
/// (`minima::au_plus_le_minimum`) ? Un minimum qui ne se lit pas ne se sait pas atteint : non, et ce qui a change se fait
/// signer.
fn au_minimum(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois, laquelle: &dyn Fn(&Paie) -> Option<usize>) -> R<bool> {
    let lu = (|| -> R<bool> {
        let Some(mut paie) = paie_ecrite_relue(ctx, compagnie, o, version, mois)? else { return Ok(false) };
        let Some(i) = laquelle(&paie) else { return Ok(false) };
        let vue = crate::vue_requise(&ctx.lu, mois)?;
        let numero = o.carte().numero.as_ref();
        let Some(carte) = vue.engagements.iter().find(|c| numero.is_some() && c.numero.as_ref() == numero) else { return Ok(false) };
        let compte = crate::minima::compte_du_salarie(&ctx.lu.regles()?, &vue, &paie.salarie.id, crate::minima::CarteDuCompte::Ecrite(carte))?;
        paie.ecrire().compte_du_mois = Some(compte);
        crate::minima::au_plus_le_minimum(ctx, &paie, i)
    })();
    Ok(socle::echec::de_cote(lu)? == Some(true))
}

/// Les clauses d'une carte (`CLAUSES`), sans les lignes d'un contrat paye au mois. Ses lignes sont ce qu'elles conviennent,
/// jour par jour (`LignePaie::convenues`) : quatre cachets au meme taux disent la meme chose sur une ligne ou sur deux.
fn clauses_de(c: &Carte, mensuel: bool) -> Carte {
    clauses_au_lieu(c, c.lieu.as_deref(), mensuel)
}

/// Les clauses d'une carte (`clauses_de`) d'un contrat qui se joue a `lieu` : un jour qui redit ce lieu ne dit rien de plus.
fn clauses_au_lieu(c: &Carte, lieu: Option<&str>, mensuel: bool) -> Carte {
    let mut out = Carte::default();
    for k in CLAUSES.into_iter().filter(|k| !(mensuel && *k == Champ::Lignes)) {
        out.prendre(c, k);
    }
    out.lignes = out.lignes.map(|l| crate::LignePaie::convenues_au_lieu(&l, lieu));
    out
}

/// Les clauses d'une saisie gardee (`saisie_de`) : celles de son premier mois, chaque changement d'une clause, et
/// celles que les faits de chaque mois d'apres disent. Une version sans saisie n'en dit aucune.
fn clauses(saisie: Option<&stock::Saisie>, mensuel: bool) -> Option<stock::Saisie> {
    saisie.map(|s| clauses_de_la_saisie(s, mensuel))
}

/// LES CLAUSES DE DEUX SAISIES DU MEME ENGAGEMENT, telles qu'elles se comparent (`clauses`) : l'emploi ecrit de l'une
/// qui est la fiche que l'autre lisait ne se compare pas (`stock::Saisie::emploi_comparable`).
fn deux_clauses(a: Option<&stock::Saisie>, b: Option<&stock::Saisie>, mensuel: bool) -> (Option<stock::Saisie>, Option<stock::Saisie>) {
    match (a, b) {
        (Some(x), Some(y)) if !stock::Saisie::emploi_comparable(x, y) => {
            (Some(clauses_de_la_saisie(&x.sans_l_emploi(), mensuel)), Some(clauses_de_la_saisie(&y.sans_l_emploi(), mensuel)))
        }
        _ => (clauses(a, mensuel), clauses(b, mensuel)),
    }
}

/// Les clauses de deux saisies du meme engagement different-elles (`deux_clauses`) ?
fn clauses_differentes(a: Option<&stock::Saisie>, b: Option<&stock::Saisie>, mensuel: bool) -> bool {
    let (x, y) = deux_clauses(a, b, mensuel);
    x != y
}

fn clauses_de_la_saisie(s: &stock::Saisie, mensuel: bool) -> stock::Saisie {
    let avenants = s
        .avenants
        .iter()
        .map(|a| stock::Avenant { depuis: a.depuis, termes: clauses_de(&a.termes, mensuel), retires: a.retires.iter().copied().filter(|c| CLAUSES.contains(c)).collect(), retire_le_cadre: false })
        .filter(|a| !a.retires.is_empty() || !a.termes.muette())
        .collect();
    stock::Saisie {
        carte: clauses_de(&s.carte, mensuel),
        avenants,
        // Un mois dont les faits ne disent aucune clause (un repas ajoute) ne se distingue pas d'un mois sans faits.
        faits: s.faits.iter().map(|(m, f)| (*m, clauses_au_lieu(f, f.lieu.as_deref().or(s.carte.lieu.as_deref()), mensuel))).filter(|(_, f)| !f.muette()).collect(),
        metiers_crees: s.metiers_crees.clone(),
    }
}

/// Ce qu'un envoi parti sur une version passee demande de refaire, le present ayant change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ARefaire {
    /// Le contrat est parti, aucun de ses papiers n'est revenu signe, et ce qu'il dit a change (ou ne se retrouve pas) :
    /// il se refait en entier, et le nouveau annule et remplace celui qui est parti. Rien n'est conclu, rien ne se modifie
    /// par avenant (code civil, art. 1193, `atelier/reference/sources/code-civil/articles-20261203.md` : « Les contrats
    /// ne peuvent être modifiés ou révoqués que du consentement mutuel des parties »).
    Contrat,
    /// Le contrat est signe (revenu signe, ou signe hors du logiciel) et ce qu'il dit a change depuis son dernier papier
    /// parti : un avenant a faire signer, qui dit ce qui change depuis le dernier papier signe, parti sur la version
    /// `depuis` (le contrat ou son dernier avenant signe). Un avenant parti et pas revenu signe se refait sous son numero.
    /// `None` : le contrat a ete signe hors du logiciel et aucun avenant n'est revenu signe ; ce qu'il disait est ce que
    /// dit le premier mois (`stock::DATES`).
    Avenant { depuis: Option<VersionDeLEngagement> },
    /// La DPAE est partie sur la version `depuis` avec la date d'embauche `debut_declare`, qui a change.
    Dpae { depuis: VersionDeLEngagement, debut_declare: Option<Jour> },
    /// Les documents de `mois` sont partis sur la version `depuis`, et sa paie a change : un bulletin rectificatif.
    Bulletin { mois: Mois, depuis: VersionDeLEngagement },
    /// La DSN de `mois` est partie sur la version `depuis`, et sa paie a change : un annule-et-remplace, ou la correction
    /// dans une DSN suivante (la couche des declarations tranche, a l'echeance).
    Dsn { mois: Mois, depuis: VersionDeLEngagement },
}

/// LA VERSION EN VIGUEUR AU DEPART de chaque envoi, comparee au present de l'engagement valide `v` : ce qui est a
/// refaire. Pour chaque sorte d'envoi (et chaque mois des documents et des DSN), le dernier parti fait foi ; parti sur la
/// version presente, il est a jour.
pub fn a_refaire(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs) -> R<Vec<ARefaire>> {
    a_refaire_parmi(ctx, compagnie, v, departs, &|_| true)
}

/// `a_refaire`, pour les seules sortes d'envoi que `sorte` retient : ce qui ne se demande pas ne se compare pas (les paies
/// des documents et des DSN partis, pour qui ne cherche que l'avenant d'un contrat).
pub fn a_refaire_parmi(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs, sorte: &dyn Fn(Envoi) -> bool) -> R<Vec<ARefaire>> {
    let siens = ses_departs(&v.objet, departs);
    let present = v.version();
    let actuelle = v.objet.brut.valide.as_ref();
    let presente = actuelle.and_then(|a| a.saisie.as_ref());
    let mut derniers: BTreeMap<(u8, Option<Mois>), &Depart> = BTreeMap::new();
    for d in siens.iter().filter(|d| sorte(d.envoi)) {
        let rang = match d.envoi {
            // Les papiers du contrat se decident ensemble (`etat_des_papiers`).
            Envoi::Contrat => continue,
            Envoi::Dpae => 1,
            Envoi::Documents => 2,
            Envoi::Dsn => 3,
            Envoi::Signalement => 4,
        };
        derniers.insert((rang, d.mois), d);
    }
    let mut out = Vec::new();
    // Ce qui ne se compare pas (`AFaire::Inconnu`) se dit sur le contrat, par ceux qui lisent `etat_des_papiers`.
    if sorte(Envoi::Contrat) {
        match etat_des_papiers(ctx, compagnie, v, departs)?.a_faire {
            AFaire::Contrat => out.push(ARefaire::Contrat),
            AFaire::Avenant { depuis, .. } => out.push(ARefaire::Avenant { depuis }),
            AFaire::Rien | AFaire::Inconnu(_) => {}
        }
    }
    for d in derniers.into_values() {
        if Some(d.version) == present {
            continue;
        }
        let Some(passee) = v.version_numero(d.version) else { continue };
        let paie = |x: stock::Version, m: Mois| paie_ecrite_de_la_version(&ctx.racine, &v.objet, x, m);
        // Le debut que la version a valide ; une version sans saisie n'en dit pas.
        let debut = |s: Option<&stock::Saisie>| s.and_then(|s| s.carte.debut_lu());
        match d.envoi {
            // Compares a part, avant cette boucle.
            Envoi::Contrat => {}
            Envoi::Dpae => {
                let (avant, maintenant) = (debut(passee.saisie()), debut(presente));
                // Une carte qui ne se lit plus en entier ne se compare pas.
                let se_compare = !passee.est_illisible() && !v.objet.brut.a_refaire.as_ref().is_some_and(|a| a.validee);
                if se_compare && avant != maintenant {
                    out.push(ARefaire::Dpae { depuis: d.version, debut_declare: avant });
                }
            }
            // Un signalement (arret, reprise, fin de contrat) part sur sa version ; il ne porte pas de paie.
            Envoi::Signalement => {}
            Envoi::Documents | Envoi::Dsn => {
                let Some(m) = d.mois else { continue };
                // Un chapitre refuse au present a change : ce qui est parti se refait, et son document refuse en le nommant.
                if actuelle.is_some() && crate::paies::chapitre(&ctx.racine, &v.objet, m)?.is_some_and(|c| c.ecrite().is_none()) {
                    out.push(if d.envoi == Envoi::Documents { ARefaire::Bulletin { mois: m, depuis: d.version } } else { ARefaire::Dsn { mois: m, depuis: d.version } });
                    continue;
                }
                let presente = match actuelle {
                    Some(a) => paie(stock::Version::Presente(a), m)?,
                    None => None,
                };
                // Chacun se compare sur ce qu'il montre : la DSN (`PaieEcrite::ce_que_la_dsn_lit`), le bulletin
                // (`meme_bulletin`).
                let egaux = |a: &PaieEcrite, b: &PaieEcrite| match d.envoi {
                    Envoi::Dsn => chiffres_egaux(&a.ce_que_la_dsn_lit(), &b.ce_que_la_dsn_lit()),
                    _ => meme_bulletin(a, b),
                };
                // Un bulletin se refait sur une paie du mois : sans paie du mois au present (le contrat a quitte ce
                // mois apres l'envoi de ses documents), aucun bulletin ne se fabrique, et aucun ne s'annonce.
                // Celle de la version partie ne se lit plus : rien ne dit qu'elles sont egales, elle se refait.
                let partie = match paie(passee, m) {
                    Ok(p) => p,
                    Err(e) if e.vient_du_disque() => return Err(e),
                    Err(_) => {
                        out.push(if d.envoi == Envoi::Documents { ARefaire::Bulletin { mois: m, depuis: d.version } } else { ARefaire::Dsn { mois: m, depuis: d.version } });
                        continue;
                    }
                };
                let change = match (partie, presente) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(&a, &b) && !egaux(&a, &b),
                    (Some(_), None) => d.envoi == Envoi::Dsn,
                    (a, b) => a.is_some() != b.is_some(),
                };
                if change {
                    out.push(if d.envoi == Envoi::Documents {
                        ARefaire::Bulletin { mois: m, depuis: d.version }
                    } else {
                        ARefaire::Dsn { mois: m, depuis: d.version }
                    });
                }
            }
        }
    }
    Ok(out)
}

/// LA SEULE DECISION SUR LES PAPIERS A SIGNER D'UN ENGAGEMENT, depuis trois choses : le dernier papier signe (ce qu'il a
/// dit : la version sur laquelle il est parti), le papier qui attend (le plus recent, pas signe), et l'engagement
/// present. Un papier signe, on ne compare qu'a lui ; un seul papier attend sa signature, le plus recent
/// (`papier_qui_peut_attendre`). Les papiers sont ceux que la lecture du journal a notes pour ce contrat
/// (`Departs::papiers`) : le contrat, le contrat refait, les avenants, chacun signe ou non (`Papier::signe`). Un papier
/// parti sans dire sa version reste un papier parti ; ce qu'il a dit se retrouve par la version en vigueur a son depart
/// (`version_dite`). Rien de signe : le dernier papier a jour attend, sinon le contrat se refait. Signe (ici, ou hors du
/// logiciel) : rien a faire si l'engagement ne change rien a ce que le papier signe a promis
/// (`le_contrat_change` ; l'avenant qui attendait n'attend plus) ;
/// sinon l'avenant qui attend vaut s'il est a jour, ou se refait. Un contrat signe hors du logiciel n'a d'avenant que
/// pour un terme date apres son premier mois (`stock::DATES`). Ne se compare pas, et se dit sur ce contrat seul
/// (`AFaire::Inconnu`) : un papier signe dont la version ne se retrouve pas, un avenant parti sans numero. Tous les
/// lecteurs (la boite, l'etape Contrat, la pastille, l'horloge, l'avenant, les gestes qui envoient) lisent ceci.
pub fn etat_des_papiers(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs) -> R<EtatDesPapiers> {
    let _posee = socle::pile::question("les papiers d'un contrat", format!("{:?} {:?}", v.objet.place, v.version()))?;
    let papiers = ses_papiers(&v.objet, departs);
    let signe = papiers.iter().rfind(|p| p.signe.is_some());
    let dernier = papiers.last();
    // Signe hors du logiciel : un contrat parti avant n'attend plus. Ce qui ne se lit pas se dit dans la decision.
    let ailleurs = match signe {
        Some(_) => Ok(false),
        None => signe_ailleurs(ctx, &v.objet),
    };
    let attente = papier_qui_peut_attendre(papiers, matches!(ailleurs, Ok(true)));
    // Le contrat qui se refait : le dernier contrat parti (pas un avenant), qui n'est pas signe puisque rien ne l'est.
    let contrat_parti = papiers.iter().rfind(|p| p.avenant.is_none());
    // UN AVENANT PARTI SANS NUMERO ne se place pas parmi les papiers du contrat : ni le contrat, ni un avenant qu'on
    // sache comparer ; la decision le dit sur ce contrat seul, et rien n'y attend.
    let sans_numero = match (&v.objet.carte().salarie, &v.objet.carte().numero) {
        (Some(c), Some(n)) => departs.avenant_sans_numero(c, n).then(|| {
            format!("Un avenant au contrat n° {} est parti sans dire son numéro : ce qu'il a dit ne se compare pas à l'engagement. Rien ne se refait sur ce contrat ici.", n)
        }),
        _ => None,
    };
    // CE QUI NE SE COMPARE PAS ne ferme que ce contrat : la decision dit pourquoi, rien d'autre ne se refuse (seul le
    // disque qui refuse remonte, `socle::echec::ou_son_refus`).
    let decision = (|| -> R<(AFaire, Option<&Papier>)> {
        // Une carte a completer ne dit pas encore ce que dit l'engagement.
        if let Some(a) = v.objet.brut.a_refaire.as_ref().filter(|a| a.validee) {
            return Err(refus(a.dit()));
        }
        let mensuel = v.objet.mensuel()?;
        let change = |depuis: Option<VersionDeLEngagement>| change_depuis(ctx, compagnie, v, depuis, mensuel);
        // Le papier qui attend est-il a jour ? Parti sur une version qui ne se retrouve pas, il ne l'est pas : il se refait.
        // La meme regle que pour un papier signe : qu'il attende ou soit signe ne change pas ce qui demande un avenant.
        let a_jour = |p: &Papier| -> R<bool> {
            match version_dite(v, p) {
                Some(n) => Ok(!change(Some(n))?),
                None => Ok(false),
            }
        };
        let Some(s) = signe else {
            if ailleurs.clone()? {
                // SIGNE HORS DU LOGICIEL : ce qu'il dit est ce que dit le premier mois ; l'avenant qui attend vaut s'il
                // est a jour, sinon il se refait.
                if !change(None)? {
                    return Ok((AFaire::Rien, None));
                }
                return Ok(match attente {
                    Some(a) if a_jour(a)? => (AFaire::Rien, Some(a)),
                    _ => (AFaire::Avenant { depuis: None, accord: accord_des_parties(ctx, compagnie, v, None, mensuel)?, effet: effet_de_l_avenant(ctx, compagnie, v, None)? }, attente),
                });
            }
            // RIEN N'EST SIGNE : le dernier papier a jour attend ; sinon (change, ou parti sur une version qui ne se
            // retrouve pas) le contrat se refait, et le contrat parti attend tant qu'il n'est pas refait.
            let Some(d) = dernier else { return Ok((AFaire::Rien, None)) };
            if a_jour(d)? {
                return Ok((AFaire::Rien, attente));
            }
            return Ok((AFaire::Contrat, contrat_parti));
        };
        // UN PAPIER EST SIGNE : on ne compare qu'a lui. L'engagement dit ce qu'il dit : rien a signer, et l'avenant qui
        // attendait n'attend plus.
        // Le papier signe parti sur une version qui ne se retrouve pas : l'avenant n'a pas d'ancien texte ici.
        let du_signe = version_dite(v, s).ok_or_else(|| { let e = papier_sans_version(v); socle::refus!("{} L'avenant qui dit ce qui a changé depuis s'écrit hors du logiciel.", e.phrase) })?;
        if !change(Some(du_signe))? {
            return Ok((AFaire::Rien, None));
        }
        // Un avenant au papier signe : celui qui attend vaut s'il est a jour, sinon il se refait sous son numero.
        if let Some(a) = attente {
            if a_jour(a)? {
                return Ok((AFaire::Rien, Some(a)));
            }
        }
        Ok((AFaire::Avenant { depuis: Some(du_signe), accord: accord_des_parties(ctx, compagnie, v, Some(du_signe), mensuel)?, effet: effet_de_l_avenant(ctx, compagnie, v, Some(du_signe))? }, attente))
    })();
    let (a_faire, attend, n_attend_plus) = match sans_numero {
        Some(phrase) => (AFaire::Inconnu(phrase), None, None),
        None => match socle::echec::ou_son_refus(decision)? {
            // Rien a signer et rien n'attend, quand un avenant etait parti sans revenir : il n'attend plus.
            Ok((AFaire::Rien, None)) => (AFaire::Rien, None, attente.filter(|p| p.avenant.is_some())),
            Ok((a_faire, attend)) => (a_faire, attend, None),
            Err(e) => (AFaire::Inconnu(e.to_string()), attente, None),
        },
    };
    // LA DEMANDE QUI ATTEND, et ses rappels : le meme papier, sur la meme version, reparti a la suite sans etre signe
    // (repondre au premier courriel vaut toujours).
    let demandes: Vec<Papier> = match attend {
        Some(a) => {
            let mut d: Vec<Papier> = papiers.iter().rev().skip_while(|p| !std::ptr::eq(*p, a)).take_while(|p| p.avenant == a.avenant && p.version == a.version && p.signe.is_none()).cloned().collect();
            d.reverse();
            d
        }
        None => Vec::new(),
    };
    // LE NUMERO DU PROCHAIN AVENANT : le suivant du dernier avenant signe ; aucun signe, le premier. Un avenant qui
    // attend se refait ainsi sous son numero.
    let avenant_suivant = match papiers.iter().filter(|p| p.signe.is_some()).filter_map(|p| p.avenant).max() {
        Some(n) => n.suivant(),
        None => crate::numeros::NumeroDAvenant::premier(),
    };
    Ok(EtatDesPapiers {
        signe: signe.cloned(),
        contrat_signe: contrat_signe(papiers).cloned(),
        dernier: dernier.cloned(),
        attend: attend.cloned(),
        demandes,
        a_faire,
        n_attend_plus: n_attend_plus.cloned(),
        avenant_suivant,
    })
}

/// LE CONTRAT SIGNE parmi les papiers partis d'un contrat (`Departs::papiers`) : le dernier contrat (pas un avenant)
/// revenu signe. Un contrat signe le reste : un renvoi d'une ancienne installation ne le defait pas.
pub fn contrat_signe(papiers: &[Papier]) -> Option<&Papier> {
    papiers.iter().rfind(|p| p.avenant.is_none() && p.signe.is_some())
}

/// LE JOUR QUI DATE LE CONTRAT dans un avenant, ou dans le contrat refait qui le remplace : celui de sa signature
/// (`contrat_signe`), sinon celui du depart du dernier contrat parti ; `None` : aucun contrat n'est parti.
pub fn date_du_contrat(papiers: &[Papier]) -> Option<Jour> {
    match contrat_signe(papiers).and_then(|s| s.signe) {
        Some(s) => Some(s.jour_de_paris()),
        None => papiers.iter().rfind(|p| p.avenant.is_none()).map(|p| p.le.jour()),
    }
}

/// LE PAPIER QUI PEUT ATTENDRE SA SIGNATURE parmi les papiers partis d'un contrat (`Departs::papiers`) : le dernier, s'il
/// n'est pas signe ; un papier signe, il n'attend que s'il est un avenant (un contrat qu'une ancienne installation a
/// renvoye apres une signature n'attend jamais : on ne compare qu'au papier signe). Un contrat signe hors du logiciel
/// (`signe_ailleurs`) : un contrat parti avant n'attend pas non plus. La decision dit s'il attend vraiment
/// (`etat_des_papiers`) ; un contrat sans lui n'a rien a relever.
pub fn papier_qui_peut_attendre(papiers: &[Papier], signe_ailleurs: bool) -> Option<&Papier> {
    let un_signe = signe_ailleurs || papiers.iter().any(|p| p.signe.is_some());
    papiers.last().filter(|p| p.signe.is_none() && (p.avenant.is_some() || !un_signe))
}

/// L'ACCORD DES PARTIES sur ce qu'un avenant fait signer (3090, art. 7.1 ; 1285, V.3 : « avenant écrit au plus tard 15
/// jours ouvrés après l'accord verbal des parties ») : la premiere validation, apres la version `du_signe` du papier
/// signe, qui change ce qu'il a promis (`le_contrat_change`) ; les versions passees d'abord, puis la presente. Signe hors
/// du logiciel (`du_signe` : `None`), la premiere validation dont le contrat a un terme date apres son premier mois
/// (`premier_terme_a_signer`). INFERENCE : la validation date l'accord.
fn accord_des_parties(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, du_signe: Option<VersionDeLEngagement>, mensuel: bool) -> R<Moment> {
    let signee = du_signe.map(|n| version_du_papier(v, n)).transpose()?;
    let suivantes = v.versions().iter().skip_while(|x| du_signe.is_some_and(|n| x.version != n)).skip(usize::from(du_signe.is_some()));
    for x in suivantes {
        let elle = stock::Version::Passee(x);
        let change = match signee {
            Some(s) => le_contrat_change(ctx, compagnie, &v.objet, s, elle, mensuel, &|| Ok(true)),
            None => premier_terme_a_signer(ctx, compagnie, &v.objet, elle, mensuel).map(|j| j.is_some()),
        };
        // Une version dont une page ne se lit plus ne date rien : la suivante date l'accord, et l'avenant se propose.
        if socle::echec::de_cote(change)? == Some(true) {
            return Ok(x.valide_le);
        }
    }
    Ok(v.le)
}

/// CE QUE LE PAPIER PARTI SUR LA VERSION `signee` A PROMIS CHANGE-T-IL DANS LA VERSION `autre` DU MEME ENGAGEMENT, au
/// point de se faire signer ? La seule regle de ce qui demande un avenant (Leandre, 23/12/2026 : « il faudrait que les
/// avenants, ils partent vraiment quand ils sont nécessaires ») : ses clauses (`CLAUSES`) different, une fois mis de cote
/// ce qui s'ajoute sans se signer (`saisie_a_signer`, `saisie_ramenee`), sauf une rupture seule (`seule_la_rupture`) ; ou
/// une remuneration qu'il a dite baisse (`remuneration_baissee`), qu'un contrat paye au mois ne compare pas : les
/// frais d'un mois y sont le fait de ce mois, ses autres lignes se composent. Et dans tous les cas, IL FAUT QUE LE TEXTE EN
/// CHANGE (`imprimee`, demande seulement alors ; un texte qui ne se compare pas compte pour change) : un avenant qui ne
/// modifie rien ne se demande jamais.
fn le_contrat_change(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, signee: stock::Version, autre: stock::Version, mensuel: bool, imprimee: &dyn Fn() -> R<bool>,
) -> R<bool> {
    let (promise, dite) = mois_a_mois(ctx, o, signee.saisie(), autre.saisie(), mensuel)?;
    let promise = promise.map(|s| saisie_a_signer(ctx, &s)).transpose()?;
    let dite = match (dite.map(|s| saisie_a_signer(ctx, &s)).transpose()?, &promise) {
        (Some(d), Some(p)) => Some(saisie_ramenee(ctx, compagnie, o, (signee, autre), &d, p)?),
        (d, _) => d,
    };
    if clauses_differentes(promise.as_ref(), dite.as_ref(), mensuel) {
        return Ok(!promise.as_ref().zip(dite.as_ref()).is_some_and(|(p, d)| seule_la_rupture(p, d)) && imprimee()?);
    }
    if mensuel {
        return Ok(false);
    }
    let mois = crate::paies::mois_ecrits(&ctx.lu.racine, o)?;
    Ok(remuneration_baissee(&totaux_des_remunerations(o, &ctx.lu, signee, autre, &mois)?) && imprimee()?)
}

/// LE PREMIER TERME DATE A FAIRE SIGNER, DANS LA VERSION `version`, D'UN CONTRAT SIGNE HORS DU LOGICIEL : ce qu'il disait
/// est ce que dit le premier mois ; un salaire date qui ne fait que monter au minimum ne se signe pas
/// (`saisie_ramenee`). `None` : aucun.
fn premier_terme_a_signer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mensuel: bool) -> R<Option<Jour>> {
    let Some(dite) = version.saisie().map(|s| saisie_a_signer(ctx, s)).transpose()? else { return Ok(None) };
    if dite.avenants.is_empty() {
        return Ok(None);
    }
    let signee = stock::Saisie { avenants: Vec::new(), ..dite.clone() };
    Ok(clauses_de_la_saisie(&saisie_ramenee(ctx, compagnie, o, (version, version), &dite, &signee)?, mensuel).avenants.iter().map(|a| a.depuis).min())
}

/// La version sur laquelle le papier `p` du contrat de `v` est parti. Une ancienne ligne du journal qui ne la dit pas :
/// un engagement jamais valide de nouveau n'a que sa validation presente, celle de tout papier parti ; sinon la version
/// en vigueur quand il est parti, que l'engagement garde (validee avant son depart, remplacee apres) ; un papier date
/// d'un jour seul, la validation de ce jour-la quand c'est la seule. Rien de cela (l'engagement a ete valide de nouveau
/// depuis, sans garder ce qu'il disait, ou plusieurs fois le jour du papier) : `None`, ce qu'il a dit ne se compare pas
/// (`papier_sans_version` le dit).
pub fn version_dite(v: &Valide, p: &Papier) -> Option<VersionDeLEngagement> {
    if let Some(n) = p.version {
        return Some(n);
    }
    let presente = v.objet.brut.valide.as_ref();
    if v.versions().is_empty() {
        return presente.and_then(|a| a.version);
    }
    // Valide avant `quand`, ou remplace apres : a la seconde pour un instant ; un jour seul ne se compare qu'a un autre jour.
    let avant = |m: Moment| match p.le {
        InstantOuJour::Instant(i) => m <= i,
        InstantOuJour::Jour(j) => m.jour_de_paris() < j,
    };
    let apres = |m: Moment| match p.le {
        InstantOuJour::Instant(i) => i < m,
        InstantOuJour::Jour(j) => j < m.jour_de_paris(),
    };
    if let Some(n) = presente.filter(|a| avant(a.le)).and_then(|a| a.version) {
        return Some(n);
    }
    if let Some(x) = v.versions().iter().find(|x| avant(x.valide_le) && apres(x.remplacee_le)) {
        return Some(x.version);
    }
    let InstantOuJour::Jour(j) = p.le else { return None };
    let du_jour: Vec<Option<VersionDeLEngagement>> = presente
        .filter(|a| a.le.jour_de_paris() == j)
        .map(|a| a.version)
        .into_iter()
        .chain(v.versions().iter().filter(|x| x.valide_le.jour_de_paris() == j).map(|x| Some(x.version)))
        .collect();
    match du_jour.as_slice() {
        [seule] => *seule,
        _ => None,
    }
}

/// Le refus d'un papier dont la version ne se retrouve pas (`version_dite`), qui nomme le contrat.
pub fn papier_sans_version(v: &Valide) -> socle::echec::Echec {
    let numero = crate::numeros::numero_dit(v.objet.brut.saisie.carte.numero.as_ref(), "n° ", "", "sans numéro");
    socle::refus!(
        "Un papier du contrat {} est parti sans dire la version de l'engagement qu'il portait, et l'engagement a été validé de nouveau depuis : ce qu'il a dit ne se retrouve pas.",
        numero
    )
}

/// L'ETAT DES PAPIERS A SIGNER D'UN ENGAGEMENT (`etat_des_papiers`) : le dernier papier signe, le papier qui attend sa
/// signature, et ce qu'il reste a faire.
#[derive(Debug, Clone)]
pub struct EtatDesPapiers {
    /// Le dernier papier revenu signe (le contrat, ou son dernier avenant signe) : ce a quoi un avenant se compare.
    pub signe: Option<Papier>,
    /// Le dernier contrat (pas un avenant) revenu signe : le contrat est signe, et depuis quand. Un contrat signe le
    /// reste, meme renvoye ensuite par une ancienne installation.
    pub contrat_signe: Option<Papier>,
    /// Le dernier papier parti, signe ou non.
    pub dernier: Option<Papier>,
    /// Le papier qui attend sa signature : le plus recent, pas revenu signe, tant qu'il peut encore l'etre (a jour, ou
    /// a refaire sous lui ; le contrat parti, quand c'est lui qui se refait).
    pub attend: Option<Papier>,
    /// Ce qui attend une reponse : le papier qui attend, et ses rappels (le meme papier, sur la meme version, reparti a
    /// la suite) ; c'est ce que la releve de la boite cherche.
    pub demandes: Vec<Papier>,
    pub a_faire: AFaire,
    /// L'avenant parti et pas signe qui n'attend plus : rien de ce que dit l'engagement ne se fait plus signer.
    pub n_attend_plus: Option<Papier>,
    /// Le numero de l'avenant a faire : le suivant du dernier avenant signe (celui qui attend se refait sous le sien).
    pub avenant_suivant: crate::numeros::NumeroDAvenant,
}

impl EtatDesPapiers {
    /// Le papier se refait (`AFaire::Contrat` ou `AFaire::Avenant`).
    pub fn a_refaire(&self) -> bool {
        matches!(self.a_faire, AFaire::Contrat { .. } | AFaire::Avenant { .. })
    }

    /// LE PAPIER IMPRIME A REFAIRE : celui qui attend, remis en main propre, et qui se refait. Tant que rien ne le note signe,
    /// il ne l'est pas.
    pub fn imprime_a_refaire(&self) -> Option<&Papier> {
        self.attend.as_ref().filter(|p| self.a_refaire() && !p.par_courriel)
    }

    /// LE PAPIER A CHERCHER DANS LA BOITE avant de le refaire : celui qui attend, parti par courriel, et qui se refait ;
    /// sa reponse « Je signe » est peut-etre arrivee.
    pub fn a_relever(&self) -> Option<&Papier> {
        self.attend.as_ref().filter(|p| self.a_refaire() && p.par_courriel)
    }
}

/// Ce qu'il reste a faire signer d'un engagement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AFaire {
    /// Rien : ce qui est parti dit ce que dit l'engagement (ou il attend sa signature).
    Rien,
    /// Rien n'est signe et l'engagement a change depuis le dernier papier parti (ou ce qu'il a dit ne se retrouve pas) :
    /// le contrat se refait (`ARefaire::Contrat`).
    Contrat,
    /// Le contrat est signe et l'engagement a change depuis le papier signe sur `depuis` : un avenant, neuf, ou refait
    /// sous le numero de celui qui attend (`ARefaire::Avenant`). `accord` : l'accord des parties sur ce qu'il fait
    /// signer (`accord_des_parties`) ; `effet` : le jour ou la modification prend effet (`effet_de_l_avenant`). Les deux
    /// donnent son echeance.
    Avenant { depuis: Option<VersionDeLEngagement>, accord: Moment, effet: Jour },
    /// Ce qui est parti ne se compare pas a l'engagement (la phrase dit pourquoi) : rien ne se propose pour ce contrat.
    Inconnu(String),
}

/// CE QUE DIT LE CONTRAT A-T-IL CHANGE entre la version `depuis` et la validation presente, au point de se faire signer
/// (`le_contrat_change`), et son texte en change-t-il (`avenant_modifie` : une erreur remonte) ? `None` : un contrat signe
/// hors du logiciel, compare a son premier mois : un terme date depuis (`premier_terme_a_signer`).
fn change_depuis(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, depuis: Option<VersionDeLEngagement>, mensuel: bool) -> R<bool> {
    let Some(presente) = v.objet.brut.valide.as_ref().map(stock::Version::Presente) else { return Ok(false) };
    let Some(depuis) = depuis else { return premier_terme_a_signer(ctx, compagnie, &v.objet, presente, mensuel).map(|j| j.is_some()) };
    if Some(depuis) == v.version() {
        return Ok(false);
    }
    le_contrat_change(ctx, compagnie, &v.objet, version_du_papier(v, depuis)?, presente, mensuel, &|| avenant_modifie(ctx, compagnie, v, depuis))
}

/// CE QUE DEUX VERSIONS D'UN ENGAGEMENT PAIENT D'UNE MEME REMUNERATION : ce que le papier en promettait, ce que l'autre en dit.
struct TotalCompare {
    promis: Montant,
    dit: Montant,
}

/// UNE REMUNERATION QUE LE PAPIER A DITE BAISSE-T-ELLE, les clauses restant les memes : un repas, un hotel, une prime
/// promis au contrat et baisses ou retires, ou un recalcul qui paie moins. Ce qui monte ne se signe pas : la loi, la
/// convention, ou plus que ce qui etait promis.
fn remuneration_baissee(totaux: &[TotalCompare]) -> bool {
    totaux.iter().any(|t| t.dit < t.promis)
}

/// LE TOTAL DE CHAQUE REMUNERATION que deux versions ont ecrite (`signee`, `autre`), sur ceux des `mois` que toutes deux
/// ont, additionnes (`crate::remuneration_ensemble` : un repas et sa part au-dela de la limite n'en font qu'une). Hors de la
/// comparaison : une rubrique qui ne change pas le contrat
/// (`droit::catalogue::ne_change_pas_le_contrat`), une indemnite de fin de contrat, une retenue, et les lignes d'un arret
/// ou d'une suspension (`arret_de_travail`, `suspension`) et leur maintien (`retabli`) : ce qui arrive apres la signature
/// ne change pas ce qui a ete convenu.
fn totaux_des_remunerations(o: &Objet, lu: &droit::contexte::LuDeLaCompagnie, signee: stock::Version, autre: stock::Version, mois: &[Mois]) -> R<Vec<TotalCompare>> {
    use droit::catalogue::NatureDeRubrique as N;
    let (regles, catalogues) = (lu.regles()?, lu.catalogues()?);
    let mut totaux: BTreeMap<droit::catalogue::RegleDeRubrique, TotalCompare> = BTreeMap::new();
    let mut ajouter = |p: &PaieEcrite, m: Mois, promis: bool| -> R<()> {
        for l in &p.paie.remuneration {
            let r = catalogues.rubrique(&l.code, &m.premier_jour())?;
            let regle = regles.de(&l.code);
            let comptee = !matches!(r.nature, N::Indemnite | N::Retenue) || crate::est_une_part_au_dela(&regle);
            if l.arret_de_travail || l.retabli || r.suspension || !comptee || droit::catalogue::ne_change_pas_le_contrat(&regle)? {
                continue;
            }
            let t = totaux.entry(crate::remuneration_ensemble(&regle)).or_insert(TotalCompare { promis: Montant::ZERO, dit: Montant::ZERO });
            *(if promis { &mut t.promis } else { &mut t.dit }) += l.montant;
        }
        Ok(())
    };
    for m in mois {
        let (Some(a), Some(b)) = (paie_ecrite_de_la_version(&lu.racine, o, signee, *m)?, paie_ecrite_de_la_version(&lu.racine, o, autre, *m)?) else { continue };
        if !Arc::ptr_eq(&a, &b) {
            ajouter(&a, *m, true)?;
            ajouter(&b, *m, false)?;
        }
    }
    Ok(totaux.into_values().collect())
}

/// LE CONTRAT ECRIT SUR LA VERSION `depuis` DE `v` DIT-IL AUTRE CHOSE QUE SUR LE PRESENT, un article au moins ? La
/// couche qui ecrit le contrat et l'avenant le dit (`poser_l_avenant`) : c'est elle qui sait ce que le contrat imprime,
/// et un papier qui ne changerait aucun article ne se demande pas. La decision et ce que l'avenant imprime lisent ainsi
/// la meme chose.
pub type AvenantModifie = fn(&Contexte, &VariablesDeLaCompagnie, &Valide, VersionDeLEngagement) -> R<bool>;

static AVENANT: std::sync::OnceLock<AvenantModifie> = std::sync::OnceLock::new();

/// Pose ce qui dit si l'avenant d'un contrat parti modifie un article (`AvenantModifie`), une fois pour le processus.
pub fn poser_l_avenant(f: AvenantModifie) {
    AVENANT.get_or_init(|| f);
}

fn avenant_modifie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, depuis: VersionDeLEngagement) -> R<bool> {
    // Un moteur qui n'a pas branche l'avenant est un defaut du logiciel, pas un avenant a demander : il panique (la
    // panique se note en incident), au lieu de se lire « a refaire signer ».
    let f = AVENANT.get().expect("le moteur branche l'avenant d'un contrat parti au démarrage (poser_l_avenant)");
    f(ctx, compagnie, v, depuis)
}

/// Ce qu'une rupture ecrit dans la saisie d'un engagement : sa fin, son motif, son preavis et ses dates.
const DE_LA_RUPTURE: [Champ; 10] = [
    Champ::Debut, Champ::Fin, Champ::MotifRupture, Champ::Preavis, Champ::NotificationRupture, Champ::SignatureConvention,
    Champ::EngagementLicenciement, Champ::Transaction, Champ::Numero, Champ::Lignes,
];

/// UN CONTRAT ROMPU N'A PAS D'AVENANT. Code du travail L. 1243-1 (`atelier/reference/sources/code-du-travail/
/// articles-20261028.md`) : le CDD se rompt avant l'echeance de son terme (accord des parties, faute grave, force
/// majeure, inaptitude) ; la rupture met fin au contrat signe, elle ne le modifie pas, et rien ne se refait signer. Vrai
/// quand la saisie `presente` ne differe de la saisie `partie` (celle sur laquelle le contrat est parti) que par la rupture
/// qu'elle porte : son motif (`motif_rupture`, absent de la partie), la fin et le preavis qu'il appelle, et les jours de
/// travail d'apres la fin retires (une ligne garde ses jours jusqu'a la fin, et sa quantite ne croit pas).
fn seule_la_rupture(partie: &stock::Saisie, presente: &stock::Saisie) -> bool {
    let motif_dit = |s: &stock::Saisie| s.carte.motif_rupture.is_some();
    if !motif_dit(presente) || motif_dit(partie) {
        return false;
    }
    let reste = |s: &stock::Saisie| {
        let mut s = s.clone();
        for k in DE_LA_RUPTURE {
            s.carte.ote(k);
        }
        s
    };
    if reste(partie) != reste(presente) {
        return false;
    }
    presente.carte.fin.is_some_and(|fin| crate::lignes_coupees_a_la_fin(partie.carte.lignes(), presente.carte.lignes(), fin))
}

#[cfg(test)]
mod tests_rupture {
    use super::*;

    /// Code du travail L. 1243-1 (`atelier/reference/sources/code-du-travail/articles-20261028.md`) : rompre un CDD avant
    /// son terme ne modifie pas le contrat signe, rien ne se refait signer ; changer en meme temps ce qu'il paie, si.
    #[test]
    fn un_contrat_rompu_n_a_pas_d_avenant() {
        let jours = |n: usize| ["2026-05-04", "2026-05-05", "2026-05-06", "2026-05-07", "2026-05-08"][..n].iter().map(|j| format!(r#""{}""#, j)).collect::<Vec<_>>().join(", ");
        let ligne = |n: usize, taux: &str| format!(r#"{{"forme": "unites", "rubrique": "cachet", "quantite": {{"cachets": {}}}, "taux": {}, "lieu": "Salle", "dates": [{}], "planning": []}}"#, n, taux, jours(n));
        let carte = |texte: String| crate::saisie::Carte {
            salarie: Some(IdSalarie::lire("X").unwrap()),
            spectacle: Some(droit::contexte::IdSpectacle::lire("s").unwrap()),
            numero: Some(crate::numeros::NumeroContrat::lire("X1.26.01").unwrap()),
            lignes: Some(vec![socle::forme::lire_texte(&texte, "ligne").unwrap()]),
            ..Default::default()
        };
        let saisie = |carte: crate::saisie::Carte| stock::Saisie { carte, ..Default::default() };
        let partie = saisie(carte(ligne(5, "150")));
        let rompu = |taux: &str| {
            saisie(crate::saisie::Carte {
                debut: Some(socle::forme::lire_texte("\"2026-05-04\"", "le jour du test").unwrap()),
                fin: Some(socle::forme::lire_texte("\"2026-05-06\"", "le jour du test").unwrap()),
                motif_rupture: Some(droit::natures::MotifDeRupture::CommunAccord),
                preavis: Some(crate::saisie::Preavis { genre: droit::preavis::TypeDePreavis::SansClause, debut: None, fin: None }),
                ..carte(ligne(3, taux))
            })
        };
        assert!(seule_la_rupture(&partie, &rompu("150")));
        assert!(!seule_la_rupture(&partie, &rompu("180")), "un taux change avec la rupture se refait signer");
        let raccourci = saisie(carte(ligne(3, "150")));
        assert!(!seule_la_rupture(&partie, &raccourci), "sans motif de rupture, des jours retires sont un avenant");
    }
}

/// CE QU'UN PAPIER PARTI A DIT : la version de l'engagement `v` sur laquelle il est parti (`depuis`), telle qu'elle est
/// ecrite (`saisie` ; ses paies : `paie_ecrite_de_la_version`), jamais une autre. Celle du dernier papier signe
/// (`EtatDesPapiers::signe`) est l'ancien texte d'un avenant. Sans elle, rien ne se compare : le refus nomme le contrat.
pub fn version_du_papier(v: &Valide, depuis: VersionDeLEngagement) -> R<stock::Version<'_>> {
    let numero = || crate::numeros::numero_dit(v.objet.brut.saisie.carte.numero.as_ref(), "n° ", "", "sans numéro");
    let version = v.version_numero(depuis);
    if version.is_some_and(|x| x.est_illisible()) {
        return Err(socle::refus!("Ce que disait le papier parti du contrat {} ne se lit plus dans le logiciel : le relire, et faire signer un avenant s'il dit autre chose que la carte.", numero()));
    }
    version.ok_or_else(|| {
        let numero = numero();
        socle::refus!("La version de l'engagement sur laquelle un papier du contrat {} est parti ne se retrouve pas : ce qu'il a dit ne se compare pas à l'engagement.", numero)
    })
}

/// La version `n` de l'engagement `o`, telle qu'elle est ecrite (`saisie`) : le present, la validation que
/// « Modifier… » a mise de cote, ou une version passee ; `None` si l'engagement n'a pas de version `n`. Refus : une
/// version qui ne dit pas tout ce qu'un envoi a emporte (`a_revalider`).
fn version_ecrite<'a>(ctx: &Contexte, o: &'a Objet, n: VersionDeLEngagement) -> R<Option<stock::Version<'a>>> {
    let Some(v) = o.brut.version(n) else {
        return Ok(None);
    };
    match a_revalider(ctx, o, v) {
        Some(phrase) => Err(refus(phrase)),
        None => Ok(Some(v)),
    }
}

/// La version de l'engagement `o` sur laquelle la derniere DSN qui a declare `mois` est partie (celle du mois, ou celle
/// d'un mois suivant qui a porte sa correction), telle qu'elle est ecrite ; `None` si aucune DSN n'a declare ce mois
/// pour lui.
fn version_de_la_dsn<'a>(ctx: &Contexte, o: &'a Objet, departs: &Departs, mois: Mois) -> R<Option<stock::Version<'a>>> {
    match ses_departs(o, departs).iter().rev().find(|d| d.envoi == Envoi::Dsn && d.mois == Some(mois)) {
        Some(d) => version_ecrite(ctx, o, d.version),
        None => Ok(None),
    }
}

/// Ce que la version `version` dit de `mois` (`Objet::vue` de sa saisie).
fn vue_de_la_version(o: &Objet, version: stock::Version, mois: Mois, catalogues: &R<Arc<droit::catalogue::Catalogues>>) -> R<Option<crate::saisie::Carte>> {
    let saisie = version.saisie().ok_or_else(|| socle::echec::paie_illisible("saisie"))?;
    o.d_apres_la_saisie(saisie).vue(mois, catalogues)
}

/// LE MOIS OU SE LIT LA PAIE DE LA VERSION `version` DE `o` QUE NOMME CE QUI EST PARTI EN `mois` (un contrat, un
/// avenant) : `mois` si cette version le touche ; sinon le premier mois de cette version. Ses dates ont pu faire passer le
/// contrat dans un autre mois (`Stock::ou_s_ecrit`) : la piece partie en `mois` le nomme par son numero, et ses termes
/// d'aujourd'hui se lisent au mois de ses dates. Refus : une version qui ne garde pas sa saisie.
pub fn mois_de_la_version(o: &Objet, version: stock::Version, mois: Mois, catalogues: &R<Arc<droit::catalogue::Catalogues>>) -> R<Mois> {
    let saisie = version.saisie().ok_or_else(|| socle::echec::paie_illisible("saisie"))?;
    let elle = o.d_apres_la_saisie(saisie);
    Ok(if elle.vue(mois, catalogues)?.is_some() { mois } else { elle.premier_mois() })
}

/// LA PAIE ECRITE DE `mois` DE LA VERSION `version` de l'engagement `o` (une validation, celle qu'une modification va
/// remplacer, ou une version passee, telles que l'engagement les ecrit) : la paie presente du mois pour la version presente,
/// celle que la version passee a gardee (`paies::de_la_version`) sinon ; `None` si elle n'en a pas pour ce mois.
pub fn paie_ecrite_de_la_version(racine: &Path, o: &Objet, version: stock::Version, mois: Mois) -> R<Option<Arc<PaieEcrite>>> {
    let n = version.numero();
    let presente = o.brut.valide.iter().chain(o.brut.precedente.iter()).any(|v| v.version == n);
    match n {
        Some(n) if !presente => Ok(crate::paies::de_la_version(racine, o, n, mois)?.map(Arc::new)),
        _ => Ok(crate::paies::presente(racine, o, mois)?),
    }
}

/// La paie de `mois` que la version `version` de `o` a ecrite, relue (`relire`) sur la saisie de cette version, la fiche
/// du salarie et la saisie du mois telles que son calcul les a lues (`fiches`, `MOIS_LU`), l'etat civil dit depuis en
/// plus (`SalarieDuContrat::completer_l_etat_civil`) ; `None` si cette version n'a
/// pas de paie pour ce mois. Elle porte le numero de son bulletin quand ses documents sont partis.
fn paie_de_la_version(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois) -> R<Option<Paie>> {
    let Some(ecrite) = paie_ecrite_de_la_version(&ctx.racine, o, version, mois)? else { return Ok(None) };
    let Some(vue) = vue_de_la_version(o, version, mois, &ctx.lu.catalogues)? else { return Ok(None) };
    let data = crate::saisie::VueDuMois { mois, taux_cachet: ecrite.saisie_du_mois.taux_cachet.clone(), engagements: vec![vue] };
    let eng = relire::engagements_ecrits(ctx, compagnie, &data, &[&ecrite.paie])?.pop().ok_or_else(|| socle::echec::paie_illisible("paie"))?;
    let mut fiches = ecrite.fiches.clone();
    if let Some(du_jour) = ctx.salaries.get(&fiches.paie.id) {
        std::iter::once(&mut fiches.paie).chain(&mut fiches.periodes).for_each(|f| f.completer_l_etat_civil(du_jour));
    }
    let lue = relire::paie_sur_ses_fiches(ctx, compagnie, eng, &ecrite.paie, &fiches)?;
    Ok(Some(paie_sur_son_ecrite(lue, &ecrite)))
}

/// LA PAIE DE `mois` QUE LA VERSION `version` DE `o` A ECRITE, relue de ce qu'elle a ecrit et de lui seul : son
/// engagement compris (`Engagement::de_sa_forme`), sur les fiches que son calcul a lues ; `None` si cette version n'a
/// pas de paie pour ce mois. C'est ce que le contrat disait sur cette version (l'ancien texte d'un avenant) : rien ne s'y
/// recalcule, rien ne s'y relit d'aujourd'hui (ni la saisie, ni le jour du versement, ni l'emploi).
pub fn paie_ecrite_relue(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois) -> R<Option<Paie>> {
    let Some(ecrite) = paie_ecrite_de_la_version(&ctx.racine, o, version, mois)? else { return Ok(None) };
    let eng = crate::Engagement::de_sa_forme(&ecrite.paie.engagement, crate::qui_de(&ecrite.fiches.paie.fiche)?);
    relire::paie_sur_ses_fiches(ctx, compagnie, eng, &ecrite.paie, &ecrite.fiches).map(Some)
}

/// LA PAIE DECLAREE de `mois` : celle que la version sur laquelle la derniere DSN qui a declare ce mois est partie a
/// ecrite (`paie_de_la_version`) (regle 4 : ce qui est declare se lit, il ne se recalcule pas) ; `None` si aucune DSN
/// n'a declare ce mois pour l'engagement `o`. Celle qui ne se lit plus (`Classe::PaiePartieIllisible`) : la paie validee
/// presente du mois, que la compagnie tient pour juste, dit alors son identite, son contrat et ses montants de l'annee ;
/// ce qui la separe de la declaree est la correction de ce mois, qui se compare a part et se met de cote en le disant
/// (`correction_due`, `paies_declarees`).
pub fn paie_declaree(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, departs: &Departs, mois: Mois) -> R<Option<Paie>> {
    let Some(v) = version_de_la_dsn(ctx, o, departs, mois)? else { return Ok(None) };
    match (paie_de_la_version(ctx, compagnie, o, v, mois), &o.brut.valide) {
        (Err(e), Some(presente)) if e.classe == Some(socle::echec::Classe::PaiePartieIllisible) => paie_de_la_version(ctx, compagnie, o, stock::Version::Presente(presente), mois),
        (lue, _) => lue,
    }
}

/// La paie de `mois` que la version n° `n` de l'engagement `o` a ecrite (`version_ecrite`, `paie_de_la_version`) ; `None`
/// si `o` n'a pas cette version ou qu'elle n'a pas de paie pour ce mois.
pub fn paie_de_la_version_n(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, n: VersionDeLEngagement, mois: Mois) -> R<Option<Paie>> {
    match version_ecrite(ctx, o, n)? {
        Some(v) => paie_de_la_version(ctx, compagnie, o, v, mois),
        None => Ok(None),
    }
}

/// LA PAIE PARTIE de `mois` : celle que la version sur laquelle les derniers documents de ce mois sont partis au salarie
/// a ecrite (`paie_de_la_version`), avec le numero de son bulletin ; `None` si les documents de ce mois ne sont pas partis
/// pour l'engagement `o`. C'est ce que son bulletin a paye.
pub fn paie_partie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, departs: &Departs, mois: Mois) -> R<Option<Paie>> {
    let Some(d) = ses_departs(o, departs).iter().rev().find(|d| d.envoi == Envoi::Documents && d.mois == Some(mois)) else {
        return Ok(None);
    };
    match version_ecrite(ctx, o, d.version)? {
        Some(v) => paie_de_la_version(ctx, compagnie, o, v, mois),
        None => Ok(None),
    }
}

/// Une paie declaree pour un mois, et le mois de la DSN qui l'a portee quand ce n'est pas la sienne (une correction).
pub struct Declaree {
    pub par: Option<Mois>,
    /// La version de l'engagement sur laquelle la DSN est partie.
    pub version: VersionDeLEngagement,
    pub paie: Paie,
}

/// LE TAUX DE PAS INITIALEMENT UTILISE pour un mois, ce que `declarees` (`paies_declarees`, dans l'ordre) disent : celui
/// du versement que la DSN de ce mois a declare (S21.G00.50.006 de la premiere paie declaree), que le trop-verse d'une
/// correction reprend, quelle que soit la correction et quel que soit le bulletin parti avant elle : « le taux de
/// prelevement qui avait ete applique lors du versement de l'indu de remuneration, a savoir le taux de prelevement
/// initialement utilise » (BOFiP, BOI-IR-PAS-30-10-50, § 90,
/// `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-extrait-regularisation.md`) ; « Taux declare le mois de
/// l'erreur » (S21.G00.56.006, `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.56.txt`). Le seul chemin de ce taux,
/// pour la DSN (`declarations::versement_declare::dernier_declare`) comme pour le bulletin rectificatif
/// (`routes::gestes::depart`). `None` : aucune DSN n'a declare ce mois, ou son versement n'a pas de taux.
pub fn taux_de_pas_initial(declarees: &[Declaree]) -> Option<droit::pas::TauxDePas> {
    declarees.first().and_then(|d| d.paie.pas.as_ref()).map(|p| p.taux)
}

/// CE QUI A ETE DECLARE POUR `mois`, DANS L'ORDRE, par les DSN des mois anterieurs a `avant` (`None` : par toutes les
/// DSN parties) : la paie de la version sur
/// laquelle la DSN de ce mois est partie (la derniere : un annule-et-remplace remplace la precedente), puis celle de
/// chaque correction qu'une DSN d'un mois suivant a portee (la derniere DSN de ce mois-la fait foi). Vide si aucune DSN
/// n'a declare ce mois pour l'engagement `o`. Refus : une correction portee par la DSN d'un mois posterieur a `avant`
/// (une correction se porte apres la derniere qui a declare le contrat), ou une version qui n'a pas de paie de ce mois.
pub fn paies_declarees(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, departs: &Departs, mois: Mois, avant: Option<Mois>) -> R<Vec<Declaree>> {
    let mut out: Vec<Declaree> = Vec::new();
    let non_actif = o.brut.non_actif.as_ref().map(|n| n.version);
    for (par, n) in versions_declarees(ctx, o, departs, mois, avant)? {
        // Une correction partie sur la version d'un non actif a declare la paie d'avant, annulee.
        if Some(n) == non_actif {
            if let Some(avant) = out.last().map(|d| d.paie.annulee()) {
                out.push(Declaree { par, version: n, paie: avant });
                continue;
            }
        }
        let paie = version_ecrite(ctx, o, n)?
            .map(|v| paie_de_la_version(ctx, compagnie, o, v, mois))
            .transpose()?
            .flatten()
            .ok_or_else(|| socle::refus!("{} : la version {} sur laquelle une DSN a déclaré {} n'a pas de paie de ce mois", qui_de(ctx, o), n, mois))?;
        out.push(Declaree { par, version: n, paie });
    }
    Ok(out)
}

/// Les versions que `paies_declarees` relit, dans le meme ordre, chacune avec le mois de la DSN qui l'a portee : ce qui
/// a ete declare, sans en relire les paies.
fn versions_declarees(ctx: &Contexte, o: &Objet, departs: &Departs, mois: Mois, avant: Option<Mois>) -> R<Vec<(Option<Mois>, VersionDeLEngagement)>> {
    let mut chaine: Vec<(Option<Mois>, VersionDeLEngagement)> = Vec::new();
    for d in ses_departs(o, departs).iter().filter(|d| d.envoi == Envoi::Dsn && d.mois == Some(mois)) {
        match (d.par, avant) {
            (None, _) => chaine = vec![(None, d.version)],
            (Some(p), Some(avant)) if p > avant => {
                return Err(socle::refus!(
                    "{} : une correction de {} est déjà partie dans la DSN de {}, postérieure à {}. Une correction se porte dans un mois postérieur au dernier qui a déclaré le contrat.",
                    qui_de(ctx, o),
                    mois,
                    p,
                    avant
                ))
            }
            (Some(p), Some(avant)) if p == avant => {}
            (Some(p), _) => match chaine.last_mut() {
                Some((Some(q), v)) if *q == p => *v = d.version,
                _ => chaine.push((Some(p), d.version)),
            },
        }
    }
    Ok(chaine)
}

/// LA CORRECTION DUE pour `mois` de l'engagement valide `v`, dans la DSN de `avant` (`None` : apres toutes les DSN
/// parties) : ce qui a ete declare pour ce mois par les DSN anterieures a `avant` (`paies_declarees`) quand la paie presente de `mois` n'est plus celle que la
/// derniere a declaree : la paie elle-meme ou les codes de son emploi (`codes_d_emploi`), pas le prelevement ni le compteur
/// de conges, que la DSN ne corrige pas, ni une mention, que rien de la DSN ne porte ; vide
/// quand aucune DSN n'a declare ce mois pour lui. `None` : rien a corriger, ou pas de paie presente de ce mois. La couche
/// des declarations dit si le mois se corrige ainsi (sa DSN partie, son annule-et-remplace passe). Les paies declarees ne
/// se relisent que quand la correction est due.
///
/// Due, elle se lit de ce que la derniere DSN a declare, relu sur l'engagement tel que la compagnie le lit aujourd'hui
/// (`relire::engagements_ecrits`) : une valeur a saisir de nouveau s'y lirait vide, et la correction serait fausse. Elle la
/// refuse (`Contexte::exiger_lisible`), pour ce contrat seul.
pub fn correction_due(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs, mois: Mois, avant: Option<Mois>) -> R<Option<Vec<Declaree>>> {
    if !correction_est_due(ctx, v, departs, mois, avant)? {
        return Ok(None);
    }
    exiger_lisible_pour(ctx, &v.objet)?;
    Ok(Some(paies_declarees(ctx, compagnie, &v.objet, departs, mois, avant)?))
}

/// `Contexte::exiger_lisible`, pour la paie de l'engagement `o`.
fn exiger_lisible_pour(ctx: &Contexte, o: &Objet) -> R<()> {
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::LaPaie, o.carte().debut_lu(), &o.carte().salarie, &o.carte().spectacle)
}

/// UNE CORRECTION EST-ELLE DUE pour `mois` (`correction_due`) ? La seule decision, que lisent la DSN qui porte la correction
/// et ce que « Modifier l'engagement » annonce d'une DSN qui ne se remplace plus. Une paie refusee, ou qui ne se lit plus
/// (`Echec::refuse_un_chapitre`), depuis une autre version que celle qui est declaree : la correction est due, et le mois se
/// montre. La paie presente refusee, la DSN qui porte la correction refuse en la nommant ; la paie partie illisible, elle
/// part sans cette correction, et le dit (`declarations::produire_regularisations::CorrectionsDeLaDsn`).
pub fn correction_est_due(ctx: &Contexte, v: &Valide, departs: &Departs, mois: Mois, avant: Option<Mois>) -> R<bool> {
    // La version declaree d'abord (le journal des envois) : declaree telle qu'elle est, la paie du mois ne se relit pas.
    let declarees = versions_declarees(ctx, &v.objet, departs, mois, avant);
    if declarees.as_ref().is_ok_and(|d| d.last().is_some_and(|&(_, d)| Some(d) == v.version())) {
        return Ok(false);
    }
    let presente = match v.paie_ecrite(&ctx.racine, mois) {
        Err(e) if e.refuse_un_chapitre() => return Ok(true),
        lue => lue?,
    };
    let Some(presente) = presente else { return Ok(false) };
    let Some(&(_, derniere)) = declarees?.last() else { return Ok(true) };
    let ecrite = match version_ecrite(ctx, &v.objet, derniere)?.map(|x| paie_ecrite_de_la_version(&ctx.racine, &v.objet, x, mois)).transpose() {
        Err(e) if e.refuse_un_chapitre() => return Ok(true),
        lue => lue?.flatten(),
    };
    Ok(!ecrite.is_some_and(|e| egales_sans_avis(&e.paie.sans_les_mentions(), &presente.paie.sans_les_mentions()) && codes_d_emploi(&e) == codes_d_emploi(&presente)))
}

/// LA DERNIERE DATE DE DEBUT DECLAREE de l'engagement `o` (AAAA-MM-JJ) par une DSN d'un mois anterieur a `avant` : celle
/// de la saisie de la version sur laquelle la derniere est partie, quel que soit le mois qu'elle declarait (la correction
/// d'un autre mois d'un contrat sur plusieurs mois a pu la changer). `None` : aucune.
pub fn debut_declare(ctx: &Contexte, o: &Objet, departs: &Departs, avant: Mois) -> R<Option<Jour>> {
    let Some(d) = ses_departs(o, departs).iter().rev().find(|d| d.envoi == Envoi::Dsn && d.par.or(d.mois).is_some_and(|m| m < avant)) else {
        return Ok(None);
    };
    Ok(version_ecrite(ctx, o, d.version)?.and_then(|v| v.saisie()).and_then(|s| s.carte.debut_lu()))
}

