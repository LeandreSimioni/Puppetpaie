//! LES TROIS ETATS D'UN ENGAGEMENT, pour un mois :
//!
//! - EN SAISIE (`EnSaisie`) : il se calcule a mesure pour l'ecran ; rien ne peut partir de lui ;
//! - VALIDE (`Valide`) : « Valider l'engagement » a ecrit, dans l'engagement, `valide` : la date, le numero de sa
//!   version et sa saisie telle qu'elle etait ; et, dans le fichier de chaque mois qu'il couvre (`paies`), sa paie
//!   calculee, avec l'empreinte de ce dont son calcul depend (`empreinte`). Tout ce qui part part d'elles
//!   (`validees_du_mois`, `Valide::paie`) ;
//! - DOCUMENTS PARTIS (`Partis`) : les documents du mois (bulletin, certificat Conges Spectacles, AER) sont partis au
//!   salarie ; ce mois ne se recalcule plus de lui-meme, sauf par une decision de l'editeur. La couche des envois le dit
//!   (`departs`).
//!
//! Trois types, et seul un engagement valide (ou parti, qui l'est) donne une paie a qui fabrique un document : un
//! engagement en saisie n'a pas de `paie`.
//!
//! LES VERSIONS DATEES. Tant que rien n'est parti d'un engagement, il se modifie librement, sans historique. Des qu'un
//! envoi est parti sur sa version (`departs`), une revalidation qui le change garde dans l'engagement la version d'avant
//! (`versions` : sa saisie telle qu'elle etait, la date de sa validation et celle ou elle a ete remplacee ; ses paies se
//! gardent sous son numero dans le fichier de leur mois, `paies::de_la_version`), et le present prend le numero suivant. Une
//! revalidation qui ne change rien ne fait pas de version. Une
//! version passee ne se reecrit jamais. Ce qui est a refaire (`a_refaire`) se tire de la comparaison entre le present et
//! la version sur laquelle chaque envoi est parti.
//!
//! LE RECALCUL DE LUI-MEME (`rafraichir`) : a chaque lecture d'un mois (`du_mois`, par ou passe tout ce qui lit une
//! paie validee : l'ecran, les exports, les declarations, les documents, les envois), la paie de chaque engagement
//! valide se compare a son empreinte. Si elle ne tient plus, la paie se recalcule et se reecrit ; si un chiffre a change,
//! elle dit pourquoi (`raison`) : « taux de PAS reçu » (seul le prelevement change), « règle du JJ/MM/AAAA » (une regle
//! datee s'applique : du bareme, ou une valeur datee de la compagnie, son taux AT/MP de l'annee), « calcul corrigé » (le code qui calcule a change), « un autre engagement du salarié a changé » (un
//! engagement de son salarie dans le mois), « saisie du mois modifiée » (le taux du cachet, la date de paiement), « un arrêt
//! ou une absence a changé » (un imprevu du salarie que le calcul lit), « la paie de
//! <mois> a changé » (une paie validee d'un autre mois que son calcul lit : conges, cumuls), « configuration de la
//! compagnie modifiée » (une fiche corrigee sans date nouvelle, les contrats d'organismes). Un changement qui ne change aucun chiffre ne laisse aucune trace.
//! UNE DECISION DE L'EDITEUR (« calcul corrigé », une regle datee) NE REFAIT RIEN D'ELLE-MEME : la paie qu'elle seule
//! change se lit telle qu'elle est ecrite et attend son recalcul (`RecalculAttendu`), que la personne fait d'un geste
//! (`recalculer`). Un mois dont les documents sont partis ne bouge que par elle : le recalcul fait alors une version
//! datee, comme une modification, et la paie refaite rectifie le bulletin parti.
//!
//! LE PRESENT SEUL. Un mois est EN COURS ou FINI (`fini` : ses documents et sa DSN sont partis). Seul un mois en cours se
//! recalcule a sa lecture ; un mois fini se lit tel qu'il est ecrit, et une decision de l'editeur n'y fait qu'attendre le
//! geste de la personne, comme ailleurs. Aucune paie ne s'ecrit pour un mois d'apres le present
//! (`mois_present`). Ce qu'une paie lit d'un autre mois (le compteur de conges que la paie d'avant tient pour elle) se
//! lit tel qu'il est ecrit ; une validation qui refait un mois remet a jour le report des paies parties qui le suivent
//! (`reporter`).
//!
//! MODIFIER UN ENGAGEMENT VALIDE se fait d'un geste, dans une seule ecriture de la route : il repasse en saisie
//! (`modifier`), sa validation mise de cote (`precedente`), prend sa saisie nouvelle (`stock::poser_la_saisie`) et se
//! revalide aussitot ; la validation reprend telles quelles les paies des mois dont les documents sont partis tant que la
//! saisie de leur mois n'a pas change, et fait une version si quelque chose est parti sur elle. Il ne reste jamais
//! rouvert.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use droit::contexte::IdSalarie;

use crate::calcul::Paie;
use crate::departs::{Depart, Departs, Envoi, Papier};
use crate::paie_ecrite::{FormeDePaie, PaieEcrite, Recalcul};
use crate::Avis;
use crate::saisie::{Carte, Champ, RangDansLeMois};
use crate::stock::{self, Objet, VersionDeLEngagement};
use crate::{empreinte, relire};
use crate::variables::VariablesDeLaCompagnie;
use droit::contexte::{CleLue, Contexte};
use socle::date::{Jour, PeriodeOuverte};
use socle::fichiers::{LectureDatee, ValeurLue};
use socle::mois::{Graphie, Mois};
use socle::paris::{InstantOuJour, Moment};
use socle::grandeurs::Montant;
use socle::echec::{refus, Echec, R};

/// POURQUOI UNE PAIE SE RECALCULE (`raison`). Elle s'ecrit par sa phrase (`Display`), que la paie ecrite garde
/// (`Recalcul::raison`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaisonDuRecalcul {
    /// Le taux de prelevement a la source a change.
    TauxDePas,
    /// Une regle datee nouvelle s'applique : une regle du code, ou une valeur datee de la configuration de la compagnie.
    RegleDu(Jour),
    /// Le code qui calcule a change (le moteur, ou les baremes et catalogues qu'il livre).
    CalculCorrige,
    /// Un autre engagement valide du meme salarie dans le mois, que le calcul lit, a change (la deduction forfaitaire
    /// specifique deja retenue, `calcul::dfs_deja_deduite`).
    AutreEngagement,
    /// Ce que la saisie du mois pose pour tous ses engagements (taux du cachet, date de paiement) a change.
    SaisieDuMois,
    /// Un arret ou une suspension du salarie (le magasin des imprevus, `imprevus::DOSSIER`), que le calcul lit, a change.
    Imprevu,
    /// La paie d'un autre mois que le calcul lit (conges, cumuls, salaire de reference), validee ou reprise d'un ancien
    /// logiciel, a change.
    PaieDUnAutreMois(Mois),
    /// La configuration de la compagnie a change sans valeur datee nouvelle (une fiche corrigee, les contrats
    /// d'organismes).
    Configuration,
}

/// UNE PAIE QUI ATTEND SON RECALCUL : une decision de l'editeur (le code qui calcule, une regle datee, arrives avec la
/// mise a jour) change ses chiffres, et rien d'autre n'a change pour elle. Elle ne se refait pas d'elle-meme : elle se
/// lit telle qu'elle est ecrite, le mois le dit, la personne la refait (`recalculer`, le geste « Recalculer les
/// paies ») et sa DSN attend (Leandre, 02/12/2026 : « ça doit être une action de la personne »). Sa phrase dit pourquoi
/// (`phrase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecalculAttendu {
    /// Une regle datee nouvelle s'applique a son mois.
    RegleDu(Jour),
    /// Le code qui calcule a change.
    CalculCorrige,
}

impl RecalculAttendu {
    /// LA DECISION DE L'EDITEUR QUI ATTEND, tiree de ce qui a change dans l'empreinte `ecrite` d'une paie de `mois` : la
    /// regle datee la plus recente qui s'applique au mois et qu'elle n'avait pas, sinon le code qui calcule
    /// (`empreinte::code_ou_regle_change`). Rien ne se calcule : une paie dont le recalcul refuse dit aussi pourquoi elle
    /// attend.
    fn de_l_empreinte(ctx: &Contexte, ecrite: &crate::paie_ecrite::Empreinte, mois: Mois) -> R<RecalculAttendu> {
        let nouvelle = empreinte::regles(ctx, &mois.dernier_jour())?.into_iter().filter(|r| !ecrite.regles.contains(r)).max();
        Ok(match nouvelle {
            Some(j) => RecalculAttendu::RegleDu(j),
            None => RecalculAttendu::CalculCorrige,
        })
    }

    /// La raison que la paie refaite ecrit (`Recalcul::raison`) : la meme.
    fn raison(self) -> RaisonDuRecalcul {
        match self {
            RecalculAttendu::RegleDu(j) => RaisonDuRecalcul::RegleDu(j),
            RecalculAttendu::CalculCorrige => RaisonDuRecalcul::CalculCorrige,
        }
    }

    /// Pourquoi la paie attend, pour une phrase : la phrase de sa raison (« règle du 01/01/2027 », « calcul corrigé »).
    pub fn phrase(self) -> String {
        self.raison().to_string()
    }
}

/// UNE PAIE QUI ATTEND SON RECALCUL (`Valide::attend`) : qui (`qui_de`), pourquoi (`RecalculAttendu`), et ce que son
/// recalcul change (`CeQueChangeLeRecalcul`).
#[derive(Debug, Clone)]
pub struct Attente {
    pub qui: String,
    salarie: Option<IdSalarie>,
    pub pourquoi: RecalculAttendu,
    pub change: CeQueChangeLeRecalcul,
}

/// CE QUE CHANGE LE RECALCUL QU'UNE PAIE ATTEND : ce que la DSN declare (`PaieEcrite::ce_que_la_dsn_lit`), le bulletin
/// seul, ou rien qu'on sache : le recalcul refuse, avec son refus, et la paie ne se refait pas.
#[derive(Debug, Clone)]
pub enum CeQueChangeLeRecalcul {
    LaDsn,
    LeBulletinSeul,
    Refuse(Echec),
}

impl Attente {
    /// LA DSN L'ATTEND-ELLE ? Oui quand ce qu'elle declare change, ou quand le recalcul refuse (rien ne dit qu'il ne le
    /// change pas) ; non quand seul le bulletin change.
    pub fn retient_la_dsn(&self) -> bool {
        !matches!(self.change, CeQueChangeLeRecalcul::LeBulletinSeul)
    }

    /// Le salarie de la paie qui attend.
    pub fn salarie(&self) -> Option<&IdSalarie> {
        self.salarie.as_ref()
    }

    /// Le refus du recalcul, quand il refuse.
    pub fn refus(&self) -> Option<&Echec> {
        match &self.change {
            CeQueChangeLeRecalcul::Refuse(e) => Some(e),
            _ => None,
        }
    }
}

impl std::fmt::Display for RaisonDuRecalcul {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RaisonDuRecalcul::TauxDePas => f.write_str("taux de PAS reçu"),
            RaisonDuRecalcul::RegleDu(jour) => write!(f, "règle du {}", jour.jj_mm_aaaa()),
            RaisonDuRecalcul::CalculCorrige => f.write_str("calcul corrigé"),
            RaisonDuRecalcul::AutreEngagement => f.write_str("un autre engagement du salarié a changé"),
            RaisonDuRecalcul::SaisieDuMois => f.write_str("saisie du mois modifiée"),
            RaisonDuRecalcul::Imprevu => f.write_str("un arrêt ou une absence a changé"),
            RaisonDuRecalcul::PaieDUnAutreMois(m) => write!(f, "la paie {} a changé", socle::texte::de(&m.libelle(socle::mois::Graphie::Accentuee))),
            RaisonDuRecalcul::Configuration => f.write_str("configuration de la compagnie modifiée"),
        }
    }
}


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

/// LE MOIS DU PRESENT : celui de l'horloge (`Contexte::aujourdhui` : la date du geste, la veille ou le jour). Aucune paie
/// ne s'ecrit pour un mois d'apres : elle se calcule quand il devient le present, avec les regles qui le regissent.
pub fn mois_present(ctx: &Contexte) -> Mois {
    ctx.aujourdhui.mois_civil()
}

/// UN MOIS FINI, pour l'engagement dont `siens` est ce qui est parti : ses documents de `mois` sont partis au salarie et
/// une DSN partie l'a declare pour ce mois (une DSN refusee au depot ou au bilan n'est pas partie). Sa paie se lit telle
/// qu'elle est ecrite ; une decision de l'editeur qui la change attend le geste de la personne (`recalculer`). Un mois qui
/// n'est pas fini est EN COURS : il se recalcule de lui-meme a sa lecture.
pub fn fini(siens: &[Depart], mois: Mois) -> bool {
    documents_partis(siens, mois).is_some() && siens.iter().any(|d| d.envoi == Envoi::Dsn && d.mois == Some(mois))
}

/// LES PAIES DECLAREES AVANT `mois` QUI ATTENDENT LEUR RECALCUL, pour les salaries `salaries` : chaque mois paye d'avant
/// se lit (`du_mois`), et chaque paie dont la DSN de son mois est partie et dont le recalcul attendu la retient
/// (`Attente::retient_la_dsn`) se rend avec son mois. Sa correction part avec la DSN suivante de son salarie : celle-ci
/// l'attend. Un mois d'un exercice clos (`clos`, ce que dit la cloture de l'exercice) ne se recalcule pas : sa paie
/// n'attend rien, et il se saute.
pub fn declarees_avant_qui_attendent(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, salaries: &[IdSalarie], clos: &dyn Fn(Mois) -> R<bool>) -> R<Vec<(Mois, Attente)>> {
    let mut out = Vec::new();
    for m in crate::paies::mois_payes(&ctx.racine)?.into_iter().filter(|m| *m < mois) {
        if clos(m)? {
            continue;
        }
        for e in du_mois(ctx, compagnie, m, departs)? {
            let Some(v) = e.valide() else { continue };
            let Some(a) = v.attend().filter(|a| a.retient_la_dsn() && a.salarie.as_ref().is_some_and(|s| salaries.contains(s))) else { continue };
            if ses_departs(&v.objet, departs).iter().any(|d| d.envoi == Envoi::Dsn && d.mois == Some(m)) {
                out.push((m, a.clone()));
            }
        }
    }
    Ok(out)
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
    /// Pourquoi la paie du mois lu ne s'est pas ecrite : le refus du recalcul (`du_mois`), quand elle manque, ou quand il
    /// dit une saisie a finir (`saisie_incomplete`) : la paie ecrite ne tient plus, et elle ne se lit pas.
    refus: Option<Echec>,
    /// La paie d'un mois qu'une validation en cours vient de calculer (`engagements_valides_du_mois`) : elle se lit en place de l'ecrite.
    en_cours: Option<(Mois, Arc<PaieEcrite>)>,
    /// La paie du mois lu attend son recalcul (`du_mois`) : elle se lit telle qu'elle est ecrite.
    attend: Option<Attente>,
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
        Some(Valide { objet, le, refus: None, en_cours: None, attend: None })
    }

    /// La paie du mois lu attend-elle son recalcul (`Attente`) ? `None` : elle est juste, ou elle s'est refaite.
    pub fn attend(&self) -> Option<&Attente> {
        self.attend.as_ref()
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

    /// La paie ecrite de `mois` (`{"paie", "fiches", "pas"?, "empreinte", "recalcul"?}`), si elle l'est ; une paie ecrite
    /// qui ne se lit pas se refuse.
    pub fn paie_ecrite(&self, racine: &Path, mois: Mois) -> R<Option<Arc<PaieEcrite>>> {
        if self.refus.as_ref().is_some_and(crate::saisie_incomplete) {
            return Ok(None);
        }
        match &self.en_cours {
            Some((m, p)) if *m == mois => Ok(Some(p.clone())),
            _ => Ok(crate::paies::presente(racine, &self.objet, mois)?),
        }
    }

    /// Pourquoi la paie de `mois` s'est recalculee d'elle-meme, et quand.
    pub fn recalcul(&self, racine: &Path, mois: Mois) -> R<Option<Recalcul>> {
        Ok(self.paie_ecrite(racine, mois)?.and_then(|p| p.recalcul.clone()))
    }

    /// LA PAIE DE `mois`, TELLE QU'ELLE A ETE VALIDEE : ce que lit ce qui fabrique un document. `data` : la saisie du mois
    /// (`Stock::vue_du_mois`), `i` : le rang de l'engagement dans cette saisie.
    pub fn paie(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois, i: RangDansLeMois) -> R<Paie> {
        socle::compteurs::compter(socle::compteurs::Compteur::PaiesValideesRelues);
        let mois = data.mois;
        let x = self.paie_ecrite(&ctx.racine, mois)?.ok_or_else(|| match &self.refus {
            Some(r) => r.clone().reformuler(|p| format!("{} : la paie de {} ne se calcule pas. {}", qui_de(ctx, &self.objet), mois.libelle(Graphie::Accentuee), p)),
            None => socle::refus!(
                "{} : la paie de {} n'est pas calculée. Revalidez l'engagement : ouvrez sa carte, puis « Modifier l'engagement ».",
                qui_de(ctx, &self.objet),
                mois.libelle(Graphie::Accentuee)
            ),
        })?;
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
    let o = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(cle, numero).ok_or_else(|| socle::refus!("{} : pas d'engagement de {} au contrat {}", mois, cle, numero))?;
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
        return Err(socle::refus!("{} : l'engagement de {} au contrat {} n'a pas de paie validee", mois, cle, numero));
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
        crate::paies::poser(racine, &o, mois, Some(p))?;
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
    let salarie = c.salarie.as_ref().ok_or_else(|| socle::fichiers::absent("salarie"))?;
    // Un engagement sans debut n'a pas de contrat.
    let signe = crate::debut_brut(&o.brut).map(|debut| crate::signe_ailleurs_de(&ctx.lu, &nat, salarie, debut, c.numero.as_ref(), o.fichier));
    Ok(signe.transpose()?.is_some_and(|oui| oui))
}

/// Qui est l'engagement `o`, pour une phrase de l'ecran : « MARTIN Lou (contrat du 20/11/2026) » (`crate::salarie_nomme`).
pub fn qui_de(ctx: &Contexte, o: &Objet) -> String {
    let debut: String = crate::debut_brut(&o.brut).map(|j| j.jj_mm_aaaa()).into_iter().collect();
    format!("{} (contrat du {})", crate::salarie_nomme(ctx, o.carte().salarie.as_ref()), debut)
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
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero).and_then(Valide::de))
}

/// L'etat de chaque engagement que `mois` montre, tel qu'il est ecrit, sans le recalcul de lui-meme, d'apres ce qui est
/// parti (`departs`, que la couche du dessus lit) : ce que lit un bilan qui ne lit aucune paie.
pub fn tels_qu_ecrits(ctx: &Contexte, mois: Mois, departs: &Departs) -> R<Vec<Etat>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)?.into_iter().map(|o| etat(o, mois, departs)).collect())
}

/// Ce qui manque a la validation (ou a la version ecrite) `v` de `o` pour qu'un envoi en parte et qu'on y relise ce qui
/// est parti, dit en une phrase ; `None` quand rien ne manque.
fn a_revalider(ctx: &Contexte, o: &Objet, v: stock::Version) -> Option<String> {
    let mut manque = Vec::new();
    if v.numero().is_none() {
        manque.push("son numero de version".to_string());
    }
    if v.saisie().is_none() {
        manque.push("sa saisie".to_string());
    }
    (!manque.is_empty()).then(|| {
        format!(
            "{} : sa validation ne porte pas {}. Cet engagement est a revalider : ouvrir sa carte, puis « Modifier l'engagement » ; rien n'est ecrit.",
            qui_de(ctx, o),
            manque.join(", ni ")
        )
    })
}

/// LA LECTURE DE L'ENGAGEMENT VALIDE : l'etat de chaque engagement que `mois` montre, dans l'ordre de l'ecran, apres le
/// recalcul de lui-meme (`rafraichir`). C'est le seul chemin vers une paie validee : l'ecran, les exports, les
/// declarations, les documents et les envois lisent tous par ici, et lisent donc une paie juste.
///
/// UN RECALCUL QUE LE MOTEUR REFUSE n'est pas l'affaire de l'utilisateur : ce qui releve de lui (une saisie incomplete)
/// se refuse a la validation, avant tout calcul. L'engagement garde la paie validee, et le refus va au temoin que la
/// couche du dessus a pose (`poser_temoin`), qui le note pour l'editeur. Une paie que ce refus empeche d'ecrire (le mois
/// qu'un contrat sans terme n'avait pas encore) le porte : ce qui la lit dit pourquoi elle manque (le taux AT/MP de
/// l'annee, un bareme), et quoi faire.
pub fn du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs) -> R<Vec<Etat>> {
    Ok(lu_et_rafraichi(ctx, compagnie, mois, departs, Passe::Lecture)?.0)
}

/// « RECALCULER LES PAIES » de `mois`, le geste de la personne : chaque paie qui attend son recalcul (`RecalculAttendu`)
/// se refait par le meme chemin que le recalcul de lui-meme (`rafraichir`) : partie, elle rectifie son bulletin ; sur la
/// version d'un contrat parti, elle en fait une version, d'ou l'avenant se compare (`a_refaire`). Rend ce qui attendait,
/// dans l'ordre de l'ecran ; rien quand rien n'attendait, et rien ne change. Une paie dont le recalcul refuse ne s'est
/// pas refaite : elle se rend avec son refus (`CeQueChangeLeRecalcul::Refuse`).
pub fn recalculer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs) -> R<Vec<Attente>> {
    Ok(lu_et_rafraichi(ctx, compagnie, mois, departs, Passe::Recalcul)?.1.into_iter().map(|(_, a)| a).collect())
}

/// Les paies qui attendent leur recalcul (`Valide::attend`) parmi les etats d'un mois lus par `du_mois`, dans l'ordre de
/// l'ecran.
pub fn attendus(etats: &[Etat]) -> Vec<&Attente> {
    etats.iter().filter_map(|e| e.valide()?.attend()).collect()
}

/// CE QUE FAIT UNE LECTURE D'UN MOIS d'une paie qu'une decision de l'editeur change : la lecture (`Lecture`) la laisse
/// telle qu'elle est ecrite et dit qu'elle attend ; le geste de la personne (`Recalcul`) la refait.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Passe {
    Lecture,
    Recalcul,
}

/// Ce que `rafraichir` a fait : les etats lus, quand rien ne s'est reecrit ; chaque engagement dont le recalcul a refuse
/// (son rang dans l'ecran), avec son refus ; et chaque paie qu'une decision de l'editeur change, avec sa raison : en
/// lecture, elle attend ; au geste, elle s'est refaite.
struct Rafraichi {
    etats: Option<Vec<Etat>>,
    refus: Vec<(RangDansLeMois, Echec)>,
    attendues: Vec<(RangDansLeMois, Attente)>,
}

fn lu_et_rafraichi(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, passe: Passe) -> R<(Vec<Etat>, Vec<(RangDansLeMois, Attente)>)> {
    let (refus, attendues): (Vec<(Option<RangDansLeMois>, Echec)>, Vec<(RangDansLeMois, Attente)>) = match rafraichir(ctx, compagnie, mois, departs, passe) {
        // Rien ne s'est reecrit : les etats lus pour la verification sont ceux du mois.
        Ok(Rafraichi { etats: Some(mut etats), attendues, .. }) => {
            if passe == Passe::Lecture {
                poser_les_attentes(&mut etats, &attendues);
            }
            return Ok((etats, attendues));
        }
        Ok(Rafraichi { refus, attendues, .. }) => (refus.into_iter().map(|(i, m)| (Some(i), m)).collect(), attendues),
        // Ce qui refuse avant tout calcul refuse pour tout le mois.
        Err(m) => (vec![(None, m)], Vec::new()),
    };
    let mut etats = tels_qu_ecrits(ctx, mois, departs)?;
    if passe == Passe::Lecture {
        poser_les_attentes(&mut etats, &attendues);
    }
    let mut temoins: Vec<(&str, Option<String>)> = Vec::new();
    for (_, m) in &refus {
        // Une saisie a finir est l'affaire de l'utilisateur : ce qui lit la paie la lui dit, l'editeur n'en est pas averti.
        let vu = (m.phrase.as_str(), m.a_part.as_ref().map(socle::ecriture::json_en_ligne));
        if !temoins.contains(&vu) && !crate::saisie_incomplete(m) {
            if let Some(temoin) = TEMOIN.get() {
                temoin(&ctx.racine, mois, m);
            }
            temoins.push(vu);
        }
    }
    // Une paie qui manque (un contrat sans terme qui entre dans le mois) ne s'est pas ecrite a cause de son refus : qui la
    // lit le dit, avec sa cause (`Valide::paie`).
    // Une saisie a finir que le recalcul attend (les indemnites journalieres d'un arret, `maintien`) : la paie ecrite ne
    // tient plus, et ce qui la lit dit quoi saisir plutot que de lire une paie fausse.
    for (i, e) in RangDansLeMois::de_chacun(etats.iter_mut()) {
        let (v, parti) = match e {
            Etat::Valide(v) => (v, false),
            Etat::Partis(p) => (&mut p.valide, true),
            Etat::EnSaisie(_) => continue,
        };
        let sien = refus.iter().find(|(r, _)| r.is_none_or(|r| r == i));
        let Some((_, m)) = sien else { continue };
        if v.paie_ecrite(&ctx.racine, mois)?.is_none() || (!parti && crate::saisie_incomplete(m)) {
            v.refus = Some(m.clone());
        }
    }
    Ok((etats, attendues))
}

/// Chaque paie qui attend son recalcul (`attendues`, par rang dans l'ecran) le porte (`Valide::attend`).
fn poser_les_attentes(etats: &mut [Etat], attendues: &[(RangDansLeMois, Attente)]) {
    for (i, e) in RangDansLeMois::de_chacun(etats.iter_mut()) {
        let v = match e {
            Etat::Valide(v) => v,
            Etat::Partis(p) => &mut p.valide,
            Etat::EnSaisie(_) => continue,
        };
        v.attend = attendues.iter().find(|(r, _)| *r == i).map(|(_, a)| a.clone());
    }
}

/// Qui recoit un recalcul refuse : `(racine de la compagnie, mois, refus du moteur)`.
pub type Temoin = fn(&Path, Mois, &Echec);

static TEMOIN: std::sync::OnceLock<Temoin> = std::sync::OnceLock::new();

/// Pose le temoin des recalculs refuses (`du_mois`), une fois pour le processus.
pub fn poser_temoin(t: Temoin) {
    TEMOIN.get_or_init(|| t);
}

/// Pour chaque engagement que `mois` montre, dans l'ordre de l'ecran : est-il valide ? Ne lit aucune paie, donc ne
/// recalcule rien : ce que comptent l'accueil et le bilan d'un mois.
pub fn valides_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<bool>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)?.iter().map(Objet::est_valide).collect())
}

/// La paie ecrite de `mois` de l'engagement du salarie `cle` (la cle de sa fiche) au contrat `numero`, lue par
/// `du_mois` ; `None` s'il n'est pas valide ou n'a pas de paie ecrite pour ce mois.
pub fn paie_ecrite_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, cle: &IdSalarie, numero: &crate::numeros::NumeroContrat, departs: &Departs) -> R<Option<PaieEcrite>> {
    for e in du_mois(ctx, compagnie, mois, departs)? {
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
/// de chacun, au meme rang. Un engagement en saisie n'y est pas : aucun document ne part de lui. Un mois d'apres le
/// present n'a pas encore de paie ecrite : celle de chaque engagement valide s'y calcule, sans s'ecrire, pour ce qui part
/// avant lui (la DPAE, le contrat). `None` : aucune saisie.
pub fn validees_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>)>> {
    validees_du_mois_parmi(ctx, compagnie, mois, departs, &|_| true)
}

/// `validees_du_mois`, reduite aux engagements valides que `garder` retient : la paie d'un engagement que l'appelant ne
/// lit pas ne se relit pas.
pub fn validees_du_mois_parmi(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, garder: &dyn Fn(&Valide) -> bool) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>)>> {
    Ok(validees_lues(ctx, compagnie, mois, departs, garder, Lire::TouteLaPaie)?.map(|(data, paies, _)| (data, paies)))
}

/// Ce que lit `validees_lues` d'une paie qui ne se calcule pas faute d'une case : ce qui la fabrique (son bulletin, sa
/// DSN, ses documents) refuse avec elle (`TouteLaPaie`) ; ce qui ne fait que regarder les paies du mois (un etat, le cout
/// de l'annee : `paies_du_mois`) la met de cote, la dit (`PaieDeCote`), et lit les autres (`CeQuiSeLit`).
#[derive(Clone, Copy, PartialEq)]
enum Lire {
    TouteLaPaie,
    CeQuiSeLit,
}

/// `validees_du_mois_parmi`, et les paies mises de cote (`Lire::CeQuiSeLit`) : celle d'un engagement valide qui ne se
/// calcule pas faute d'une case (`Echec::manque_une_case`), ou dont le recalcul du mois a garde le refus
/// (`Valide::refus`), n'entre ni dans la saisie rendue ni dans les paies, et se dit a part ; tout autre refus remonte. Les paies a venir se calculent d'un calcul du mois ; s'il refuse un manque, chaque
/// salarie se calcule seul (`calculer_les_rangs` ne lit que les engagements de son salarie), et seul celui a qui la case
/// manque est mis de cote.
fn validees_lues(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, garder: &dyn Fn(&Valide) -> bool, lire: Lire,
) -> R<Option<(crate::saisie::VueDuMois, Vec<Paie>, Vec<PaieDeCote>)>> {
    let etats = du_mois(ctx, compagnie, mois, departs)?;
    let Some(data) = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)? else { return Ok(None) };
    let mut gardes = Vec::new();
    let mut paies = Vec::new();
    let mut de_cote = Vec::new();
    let mut a_venir: Vec<RangDansLeMois> = Vec::new();
    if mois > mois_present(ctx) {
        for (i, e) in RangDansLeMois::de_chacun(&etats) {
            if e.valide().is_some_and(garder) && e.paie_ecrite(&ctx.racine, mois)?.is_none() {
                a_venir.push(i);
            }
        }
    }
    // La paie calculee de chaque rang a venir, ou ce qui la refuse.
    let mut calculees: BTreeMap<RangDansLeMois, R<PaieEcrite>> = BTreeMap::new();
    if !a_venir.is_empty() {
        match calculer_les_rangs(ctx, compagnie, mois, &a_venir) {
            Ok(v) => calculees.extend(a_venir.iter().copied().zip(v.into_iter().map(Ok))),
            Err(e) if lire == Lire::CeQuiSeLit && e.manque_une_case() => {
                let mut salaries: Vec<Option<IdSalarie>> = Vec::new();
                let salarie_de = |i: &RangDansLeMois| i.dans(&data.engagements).and_then(|x| x.salarie.clone());
                for i in &a_venir {
                    if !salaries.contains(&salarie_de(i)) {
                        salaries.push(salarie_de(i));
                    }
                }
                for s in salaries {
                    let siens: Vec<RangDansLeMois> = a_venir.iter().copied().filter(|i| salarie_de(i) == s).collect();
                    match calculer_les_rangs(ctx, compagnie, mois, &siens) {
                        Ok(v) => calculees.extend(siens.iter().copied().zip(v.into_iter().map(Ok))),
                        Err(e) if e.manque_une_case() => calculees.extend(siens.iter().map(|i| (*i, Err(e.clone())))),
                        Err(e) => return Err(e),
                    }
                }
            }
            Err(e) => return Err(e),
        }
    }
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
        // Le refus que le recalcul du mois a garde (`Valide::refus`), tel qu'il est ne : la paie ne s'est pas ecrite.
        let refus_garde = match (&v.refus, calculees.contains_key(&i)) {
            (Some(r), false) if v.paie_ecrite(&ctx.racine, mois)?.is_none() => Some(r.clone()),
            _ => None,
        };
        if let (Some(r), Lire::CeQuiSeLit) = (&refus_garde, lire) {
            de_cote.push(de_cote_pour(r)?);
            continue;
        }
        let paie = match calculees.remove(&i) {
            Some(Ok(p)) => Valide { en_cours: Some((mois, Arc::new(p))), ..v.clone() }.paie(ctx, compagnie, &data, i),
            Some(Err(pourquoi)) => Err(pourquoi),
            None => v.paie(ctx, compagnie, &data, i),
        };
        let paie = match paie {
            Ok(p) => p,
            Err(pourquoi) if lire == Lire::CeQuiSeLit && pourquoi.manque_une_case() => {
                de_cote.push(de_cote_pour(&pourquoi)?);
                continue;
            }
            Err(pourquoi) => return Err(pourquoi),
        };
        paies.push(paie);
        gardes.push(i.dans(&data.engagements).cloned().ok_or_else(|| socle::echec::paie_illisible("engagements"))?);
    }
    Ok(Some((crate::saisie::VueDuMois { engagements: gardes, ..data }, paies, de_cote)))
}

/// UNE PAIE DU MOIS MISE DE COTE PAR CE QUI REGARDE LES PAIES DU MOIS (`paies_du_mois` : un etat, le cout de l'annee) :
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
        let cle = self.salarie.as_ref().ok_or_else(|| socle::fichiers::absent("salarie"))?;
        // Une paie importee : ce que l'ancien logiciel a declare, son metier par son code declare (comme `Importe::paie`).
        let sal = crate::calcul::convention_de_l_employeur(&ctx, droit::fiche::SalarieDuContrat::sans_carte(crate::fiche_du_salarie(&ctx, cle)?));
        if !droit::caisse_conges::personnel_du_spectacle(nat, &sal)? {
            return Ok(false);
        }
        let p = self.importe.paies().get(&self.mois).ok_or_else(|| refus(format!("{} : aucune paie reprise en {}", self.qui, self.mois)))?;
        let Some(contrat) = self.importe.contrat_de_la_paie(p)? else {
            return Err(refus(format!(
                "{} : ni l'engagement ni sa paie de {} ne disent le début du contrat, dont la durée dit s'il est déclaré à la caisse des Congés Spectacles",
                self.qui,
                self.mois.libelle(Graphie::Accentuee)
            )));
        };
        droit::caisse_conges::affilie(nat, &sal, &contrat)
    }
}

impl PaieDeCote {
    /// L'identite d'une paie d'ici mise de cote faute d'une case (`IdentiteDePaie::d_ici`) ; `None` : une reprise, un
    /// engagement qui ne dit pas son salarie, ou un contrat du mois qui ne se lit pas (il ne compte pas pour « paye ici »).
    pub fn identite_d_ici(&self) -> Option<IdentiteDePaie> {
        let PourquoiDeCote::Calcul(_) = self.pourquoi else { return None };
        Some(IdentiteDePaie::d_ici(self.salarie.clone()?, self.numero.clone(), self.dates?, self.mois))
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
            PourquoiDeCote::Calcul(_) | PourquoiDeCote::PayeeDeuxFois => None,
        }
    }

    /// Ce qui lui manque, en une phrase courte, sans nommer le contrat : ce que la ligne de son salarie en dit.
    pub fn manque(&self) -> String {
        match &self.pourquoi {
            PourquoiDeCote::NatureADire { .. } => format!("la nature de son contrat reste à dire ({})", crate::importe::OU_DIRE_LE_CONTRAT),
            PourquoiDeCote::Calcul(phrase) => format!("elle ne se calcule pas : {}", phrase.trim_end_matches('.')),
            PourquoiDeCote::PayeeDeuxFois => "elle est déjà payée dans ce logiciel".to_string(),
        }
    }

    /// Ce que la lecture en dit, sans nommer le contrat : « sa paie de juillet 2026 n'est pas comptée, … » ; une reprise
    /// deja payee ici, ce que l'import en dit (`phrase_deja_payee_ici`) : « janvier 2026 est déjà payé dans ce logiciel ».
    pub fn non_comptee(&self) -> String {
        let quelle = match self.pourquoi {
            PourquoiDeCote::NatureADire { .. } => "sa paie reprise",
            PourquoiDeCote::Calcul(_) => "sa paie",
            PourquoiDeCote::PayeeDeuxFois => return phrase_deja_payee_ici(self.mois, None, Graphie::Accentuee),
        };
        format!("{} de {} n'est pas comptée, {}", quelle, self.mois.libelle(Graphie::Accentuee), self.manque())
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

/// LES PAIES DE `mois`, CE QUE LISENT LES ETATS : la paie ecrite de chaque engagement valide de la saisie qui en a une
/// (`validees_du_mois`), puis celle de chaque engagement importe paye ce mois (`importe::Importe::paie` : ce que les
/// pieces de l'ancien logiciel en disent, dans les mots du moteur). Un engagement en saisie n'est pas paye. Ce qui part
/// (DSN, documents) ne lit que la saisie (`validees_du_mois`) : un mois importe a deja ete declare. Une paie qui ne se
/// compte pas (`PaieDeCote` : une paie reprise dont la nature reste a dire ou que le meme contrat paie aussi ici, une paie
/// validee qui ne se calcule pas faute d'une case) n'y est pas : elle se rend a part, et l'etat qui lit le mois la dit sans refuser le reste.
pub fn paies_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs) -> R<(Vec<PaieDuMois>, Vec<PaieDeCote>)> {
    let ici = match validees_lues(ctx, compagnie, mois, departs, &|_| true, Lire::CeQuiSeLit)? {
        Some((_, p, d)) => (p.into_iter().filter(|p| !p.sans_paie()).collect::<Vec<_>>(), d),
        None => (Vec::new(), Vec::new()),
    };
    // REGARDER N'EST JAMAIS REFUSE (« Le logiciel est doux ») : un contrat repris dont la nature reste a dire ne ferme pas
    // la lecture des autres ; il se met de cote et dit ce qui lui manque. Les autres se rangent (`Importe::paie`).
    let (validees, reprises, de_cote) = paies_du_mois_de(ctx, mois, None, ici, &|i, p| match i.a_dire() {
        true => Ok(Err(i.mise_de_cote(ctx, mois, p, PourquoiDeCote::NatureADire { chiffres: p.chiffres()? })?)),
        false => Ok(Ok(i.paie(ctx, mois)?)),
    })?;
    let mut paies: Vec<PaieDuMois> = validees.into_iter().map(PaieDuMois::Validee).collect();
    // Les versements de rappels des contrats finis : des paies de ce mois qui ne versent que des rappels.
    paies.extend(versements_valides_du_mois(ctx, compagnie, mois)?.into_iter().map(PaieDuMois::Validee));
    paies.extend(reprises.into_iter().map(PaieDuMois::Importee));
    Ok((paies, de_cote))
}

/// LES PAIES DE `mois` D'ICI ET DE L'ANCIEN LOGICIEL, LE SEUL ENDROIT QUI LES ASSEMBLE : `ici`, les paies validees que
/// le lecteur a lues (ecrites pour un etat, `paies_du_mois` ; declarees pour une DSN, `dsn::paies_de_l_annee`) avec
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
#[derive(Debug, Clone)]
pub enum PaieDuMois {
    Validee(Paie),
    Importee(crate::importe::PaieImportee),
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
        }
    }

    pub fn salarie(&self) -> &droit::fiche::SalarieDuContrat {
        match self {
            PaieDuMois::Validee(p) => &p.salarie,
            PaieDuMois::Importee(p) => &p.salarie,
        }
    }

    pub fn spectacle(&self) -> Option<&droit::fiche::Spectacle> {
        match self {
            PaieDuMois::Validee(p) => p.spectacle.as_ref(),
            PaieDuMois::Importee(p) => p.spectacle.as_ref(),
        }
    }

    /// SANS PAIE : un engagement valide sans ligne (`Engagement::sans_paie`), ou une paie importee dont aucune ligne n'est
    /// rattachee a une rubrique.
    pub fn sans_paie(&self) -> bool {
        match self {
            PaieDuMois::Validee(p) => p.sans_paie(),
            PaieDuMois::Importee(p) => p.remuneration.iter().all(|(_, r)| r.is_none()),
        }
    }

    /// La paie importee, ou `None` pour une paie validee.
    pub fn importee(&self) -> Option<&crate::importe::PaieImportee> {
        match self {
            PaieDuMois::Validee(_) => None,
            PaieDuMois::Importee(p) => Some(p),
        }
    }

    /// La paie validee, ou `None` pour une paie importee.
    pub fn validee(&self) -> Option<&Paie> {
        match self {
            PaieDuMois::Validee(p) => Some(p),
            PaieDuMois::Importee(_) => None,
        }
    }

    fn montant(&self, validee: fn(&Paie) -> Montant, importee: fn(&crate::importe::PaieImportee) -> Option<Montant>) -> Option<Montant> {
        match self {
            PaieDuMois::Validee(p) => Some(validee(p)),
            PaieDuMois::Importee(p) => importee(p),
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
        }
    }

    /// Les assiettes, chacune dans ce qu'elle compte : celles du calcul, ou celles que les pieces disent.
    pub fn bases(&self) -> &BTreeMap<droit::assiette::Assiette, crate::calcul::BaseDeCotisation> {
        match self {
            PaieDuMois::Validee(p) => &p.bases,
            PaieDuMois::Importee(p) => &p.bases,
        }
    }

    /// Les lignes de cotisation, telles que le bulletin les imprime : celles du calcul, ou celles du bulletin importe.
    pub fn cotisations(&self) -> Vec<CotisationDuMois<'_>> {
        match self {
            PaieDuMois::Validee(p) => p.lignes.iter().map(CotisationDuMois::Calculee).collect(),
            PaieDuMois::Importee(p) => p.lignes.iter().map(CotisationDuMois::Imprimee).collect(),
        }
    }

    /// LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE (`calcul::Contenu::rappels`), que comptent son brut, ses cotisations et
    /// ses nets ; aucun pour une paie importee.
    pub fn rappels(&self) -> &[crate::rappel::RappelCotise] {
        match self {
            PaieDuMois::Validee(p) => &p.rappels,
            PaieDuMois::Importee(_) => &[],
        }
    }

    /// Les lignes de cotisation de ses rappels de salaire, en difference (`rappel::RappelCotise::lignes`), telles que le
    /// bulletin les imprime sous « Au titre de … » : elles s'ajoutent a `cotisations`, dont les totaux les comptent deja.
    pub fn cotisations_des_rappels(&self) -> Vec<CotisationDuMois<'_>> {
        self.rappels().iter().flat_map(|r| r.lignes.iter().map(CotisationDuMois::Calculee)).collect()
    }

    /// L'ACTIVITE DE LA PAIE (cachets, heures, jours de travail remunere) : celle que son engagement compte, ou, pour
    /// une paie importee, celle que les pieces disent du mois (`importe::Importe::activite_du_mois`, la seule regle),
    /// chaque mesure qu'elles taisent vide.
    pub fn activite(&self) -> crate::importe::ActiviteDuMois {
        match self {
            PaieDuMois::Validee(p) => crate::importe::ActiviteDuMois { cachets: Some(p.engagement.cachets), heures: p.engagement.heures, jours: Some(p.engagement.jours) },
            PaieDuMois::Importee(p) => p.activite,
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
        }
    }
}

/// CE QUE LE GESTE A LU D'UN MOIS DU SALARIE `salarie` (la cle de sa fiche), SANS RELIRE AUCUNE PAIE (`lu_du_mois`) : la
/// saisie du mois et les engagements valides du salarie (`engagements_valides_du_mois`, sous la validation en cours),
/// dans l'ordre de l'ecran, chacun avec sa paie ecrite -- ou, quand son mois ne l'a pas encore ecrite, celle qui se
/// calcule ici sans s'ecrire (`ecrite`) ; ses versements de rappels valides, chacun avec le contrat fini qui le porte ;
/// ses paies reprises d'un ancien logiciel. Un engagement en saisie n'y est pas : ce qui n'est pas valide n'est pas paye.
/// Pendant une validation, les mois que son engagement a deja calcules s'y lisent comme ecrits (`EnValidation`). Chaque
/// part garde son refus a elle. S'en tirent l'empreinte de chaque lecture (`paies`, `paies-regularisees`,
/// `paies-intermittentes`), sans relecture, et le passe du mois (`passe_du_mois`).
pub(crate) struct LuDUnMois {
    mois: Mois,
    salarie: IdSalarie,
    /// Le contexte du mois (`Contexte::du_mois`), auquel tout se lit.
    ctx: Contexte,
    engagements: R<Engagements>,
    versements: R<Vec<(R<Objet>, crate::rappel::VersementDeRappels)>>,
    reprises: R<Vec<crate::importe::PaieReprise>>,
}

/// La saisie d'un mois, quand il en a une, et les engagements valides du salarie qu'on y lit, avec leur rang et leur paie,
/// ecrite ou calculee (`engagements_valides_du_mois`, `ecrite`).
type Engagements = (Option<Arc<(crate::saisie::VueDuMois, socle::fichiers::EmpreinteDeSaisie)>>, Vec<(RangDansLeMois, Valide, PaieDuValide)>);

/// Ce qu'une lecture retient (`LuDUnMois::retenus`) : ses engagements valides avec leur paie, ecrite ou calculee, puis
/// ses versements.
type Retenus = (Vec<(RangDansLeMois, Valide, Arc<PaieEcrite>)>, Vec<(Objet, crate::rappel::VersementDeRappels)>);

/// CE QUE LE GESTE A LU DU PASSE DE SES SALARIES (`socle::forme::une_fois_par_geste`, sur le dossier de la compagnie :
/// ce que le geste y ecrit, sur le disque ou dans un brouillon, le defait) : chaque mois d'un salarie, sous ce dont sa
/// lecture depend (`cle_du_mois`), lu (`lu_du_mois`) puis relu (`passe_du_mois`) une fois par geste. S'en servent le
/// remplisseur du panier (`variables::panier`), les empreintes des paies d'un mois (`empreinte_des_paies_validees`, sans
/// relecture) et la derniere paie d'un contrat fini, base de son versement de rappels (`derniere_paie`) : une paie
/// validee ne s'y relit qu'une fois par geste, quel que soit son lecteur.
#[derive(Default)]
struct LuDuGeste {
    lus: std::sync::Mutex<std::collections::HashMap<String, Arc<LuDUnMois>>>,
    passes: std::sync::Mutex<std::collections::HashMap<String, Arc<crate::variables::PasseDUnMois>>>,
}

/// LE CONTEXTE DU MOIS `mois` ET LA CLE DE CE QUE LE GESTE EN LIT POUR `salarie` : le mois, le salarie, ce que le contexte
/// du mois prend au calcul (`Contexte::ce_que_prend_un_calcul`) et l'etat de la validation en cours (`EN_VALIDATION`).
/// Ce qu'une autre lecture a lu ne se sert donc ni apres une ecriture, ni sous un autre contexte, ni sous un autre etat de
/// la validation.
fn cle_du_mois(ctx: &Contexte, mois: Mois, salarie: &IdSalarie) -> R<(Contexte, String)> {
    let ctx = ctx.du_mois(mois)?;
    let cle = format!("{}|{}|{}|{}", mois, salarie, ctx.ce_que_prend_un_calcul(), EN_VALIDATION.with(|e| e.borrow().1));
    Ok((ctx, cle))
}

/// CE QUE LE GESTE A LU DE `mois` POUR LE SALARIE `salarie` (`LuDUnMois`), une fois par geste, au contexte de ce mois
/// quel que soit le jour de qui le demande.
fn lu_du_mois(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<LuDUnMois>> {
    let (ctx, cle) = cle_du_mois(ctx, mois, salarie)?;
    let geste = socle::forme::une_fois_par_geste(&ctx.racine, || Ok(LuDuGeste::default()))?;
    if let Some(lu) = socle::memoire::tenu(&geste.lus).get(&cle) {
        return Ok(lu.clone());
    }
    let lu = Arc::new(LuDUnMois::lire(ctx, compagnie, mois, salarie));
    let gardee = socle::memoire::tenu(&geste.lus).entry(cle).or_insert(lu).clone();
    Ok(gardee)
}

/// LE PASSE DE `mois` DU SALARIE `salarie` (`variables::PasseDUnMois`), tel que le panier d'une paie le recoit
/// (`variables::panier`) : ce que le geste en a lu (`lu_du_mois`), ses paies relues, une fois par geste. Il se fait sous
/// un registre ecarte : ce que sa lecture lit ne compte pour aucun calcul ; qui en lit note ce que le passe porte.
pub(crate) fn passe_du_mois(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<Arc<crate::variables::PasseDUnMois>> {
    socle::fichiers::suivre(&ctx.racine, &socle::fichiers::dossier_du_code());
    let passe = (|| {
        let (contexte, cle) = cle_du_mois(ctx, mois, salarie)?;
        let geste = socle::forme::une_fois_par_geste(&contexte.racine, || Ok(LuDuGeste::default()))?;
        if let Some(p) = socle::memoire::tenu(&geste.passes).get(&cle) {
            return Ok(p.clone());
        }
        let passe = Arc::new(lu_du_mois(ctx, compagnie, mois, salarie)?.passe(compagnie));
        let gardee = socle::memoire::tenu(&geste.passes).entry(cle).or_insert(passe).clone();
        Ok(gardee)
    })();
    socle::fichiers::ecarter();
    passe
}

/// LA PAIE DU MOIS DE L'ENGAGEMENT VALIDE `v`, de rang `i` : la paie ecrite, ou, quand son mois ne l'a pas encore ecrite
/// (personne n'a lu ce mois), celle qui se calcule ici, sans s'ecrire (`calculer_les_rangs`). Ecrite plus tard, elle
/// porte les memes chiffres, et la meme empreinte (`empreinte_des_paies`).
fn ecrite(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, i: RangDansLeMois, v: &Valide) -> PaieDuValide {
    match v.paie_ecrite(&ctx.racine, mois) {
        Ok(Some(p)) => PaieDuValide::Ecrite(Ok(p)),
        Ok(None) => PaieDuValide::Calculee(
            calculer_les_rangs(ctx, compagnie, mois, &[i]).and_then(|mut p| p.pop().map(Arc::new).ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))),
        ),
        Err(e) => PaieDuValide::Ecrite(Err(e)),
    }
}

/// LA PAIE D'UN ENGAGEMENT VALIDE, telle que le passe d'un mois la lit (`ecrite`) : ecrite (lue, ou son fichier refuse),
/// ou calculee ici parce que son mois ne l'a pas ecrite (ou son calcul refuse). Une paie qui ne se calcule pas dit encore
/// son statut d'avance (`se_regularise_d_avance`) ; une paie ecrite qui ne se lit pas, non.
#[derive(Clone)]
enum PaieDuValide {
    Ecrite(R<Arc<PaieEcrite>>),
    Calculee(R<Arc<PaieEcrite>>),
}

impl PaieDuValide {
    /// La paie, ou son refus.
    fn paie(&self) -> R<Arc<PaieEcrite>> {
        match self {
            PaieDuValide::Ecrite(p) | PaieDuValide::Calculee(p) => p.clone(),
        }
    }
}

/// La paie ecrite `e` se regularise-t-elle sur l'annee ? Le statut que son calcul a lu, ecrit avec elle
/// (`relire::FichesDuCalcul`), pour la paie ou l'une de ses periodes : seule celle d'un artiste ne se regularise pas
/// (`droit::plafond::se_regularise`). Ce qui ne dit pas son statut refuse : on ne sait pas si la paie se regularise.
fn se_regularise_ecrite(e: &PaieEcrite) -> R<bool> {
    for fiche in std::iter::once(&e.fiches.paie).chain(&e.fiches.periodes) {
        if droit::plafond::se_regularise(crate::calcul::statut_de(&fiche.fiche.champs)? == droit::fiche::Statut::Artiste) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// LA PAIE `paie` DE `mois` DE L'ENGAGEMENT VALIDE `v` SE REGULARISE-T-ELLE ? Le statut de sa paie, ecrite ou calculee
/// (`se_regularise_ecrite`), une seule source par paie ; celle qui ne se calcule pas le dit d'avance, sur ce que son
/// calcul lirait (`calcul::fiche_de_l_engagement`) : l'emploi de la carte (`emploi_de_la_carte`, qui l'emporte sur la
/// fiche, `droit::emplois::emploi_de`), ou la fiche du salarie au debut du contrat, ou, paye au mois, au debut de chaque
/// periode ou sa paie se coupe pour la fiche (`periodes::jours_de_la_fiche`, ce que `periodes::bornes` coupe). Une paie
/// qui ne se calcule pas ne ferme donc pas le plafond d'un autre mois ; une paie ecrite qui ne se lit pas refuse. Seul
/// l'emploi que la carte porte aujourd'hui se lit : un avenant qui change l'emploi en cours de mois n'y coupe rien, ce
/// qui ne joue que quand le calcul de la paie refuse.
fn se_regularise_d_avance(ctx: &Contexte, mois: Mois, v: &Valide, paie: &PaieDuValide) -> R<bool> {
    match paie {
        PaieDuValide::Ecrite(p) => return se_regularise_ecrite(p.as_ref().map_err(Clone::clone)?),
        PaieDuValide::Calculee(Ok(p)) => return se_regularise_ecrite(p),
        PaieDuValide::Calculee(Err(_)) => {}
    }
    let carte = v.objet().carte();
    let qui = crate::salarie_nomme(ctx, carte.salarie.as_ref());
    let regularise = |s: droit::fiche::Statut| droit::plafond::se_regularise(s == droit::fiche::Statut::Artiste);
    if let Some(s) = crate::emploi_de_la_carte(ctx, carte, &qui)?.ecrit.statut {
        return Ok(regularise(s));
    }
    let cle = crate::conges::salarie_de(carte)?;
    let contrat = carte.contrat()?.ok_or_else(|| socle::fichiers::absent("debut"))?;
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
        let en_cours = EN_VALIDATION.with(|e| e.borrow().0.clone());
        let engagements = (|| -> R<Engagements> {
            let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
            let saisie = stock.vue_et_empreinte(mois)?;
            let valides = match &saisie {
                Some(_) => engagements_valides_du_mois(&stock, mois, Some(salarie), en_cours.as_deref())?,
                None => Vec::new(),
            };
            let valides = valides.into_iter().map(|(i, v)| {
                let e = ecrite(&ctx, compagnie, mois, i, &v);
                (i, v, e)
            });
            Ok((saisie, valides.collect()))
        })();
        let versements = (|| -> R<Vec<(R<Objet>, crate::rappel::VersementDeRappels)>> {
            let mut out = Vec::new();
            for (s, numero, v) in compagnie.versements_du_mois(mois)? {
                let Some(fait) = v.valide else { continue };
                if s == *salarie {
                    out.push((stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).and_then(|stock| contrat_fini(&ctx, stock.du_contrat(&s, &numero), &s, &numero, mois)), fait));
                }
            }
            Ok(out)
        })();
        let reprises = compagnie.reprises_du_salarie(mois, salarie);
        LuDUnMois { mois, salarie: salarie.clone(), ctx, engagements, versements, reprises }
    }

    /// CE QU'UNE LECTURE RETIENT, choisi sans relecture : ses versements que `versements` garde, quand elle en lit
    /// (chacun avec son contrat ; un contrat qui ne se lit pas refuse), et ses engagements valides que `garder` garde, sur
    /// ce que la feuille et la paie, ecrite ou calculee, disent (un engagement que `garder` ecarte ne refuse rien) ; un engagement
    /// retenu dont la paie ne se lit ni ne se calcule refuse.
    fn retenus(&self, garder: &dyn Fn(&Valide, &PaieDuValide) -> R<bool>, versements: Option<&dyn Fn(&Objet) -> R<bool>>) -> R<Retenus> {
        let mut gardes = Vec::new();
        if let Some(garde) = versements {
            for (o, fait) in self.versements.as_ref().map_err(Clone::clone)? {
                let o = o.clone()?;
                if garde(&o)? {
                    gardes.push((o, fait.clone()));
                }
            }
        }
        let mut valides = Vec::new();
        for (i, v, e) in &self.engagements.as_ref().map_err(Clone::clone)?.1 {
            if garder(v, e)? {
                valides.push((*i, v.clone(), e.paie()?));
            }
        }
        Ok((valides, gardes))
    }

    /// Toutes ses paies validees, sans ses versements.
    fn retenus_valides(&self) -> R<Retenus> {
        self.retenus(&|_, _| Ok(true), None)
    }

    /// Ses paies validees qui se regularisent, sur ce qui le dit d'avance (`se_regularise_d_avance`), et tous ses
    /// versements.
    fn retenus_regularises(&self) -> R<Retenus> {
        self.retenus(&|v, e| se_regularise_d_avance(&self.ctx, self.mois, v, e), Some(&|_| Ok(true)))
    }

    /// Ses engagements valides et ses versements de contrats d'intermittent (`contrat_intermittent`).
    fn retenus_intermittents(&self) -> R<Retenus> {
        self.retenus(&|v, _| contrat_intermittent(v.objet()), Some(&contrat_intermittent))
    }

    /// L'empreinte des paies et des versements `retenus` (`empreinte_des_paies`).
    fn empreinte(&self, (valides, versements): &Retenus) -> R<socle::fichiers::Empreinte> {
        let paies: Vec<Arc<PaieEcrite>> = valides.iter().map(|(_, _, e)| e.clone()).collect();
        empreinte_des_paies(&paies, versements)
    }

    /// CE QUE VAUT LA LECTURE DE SES PAIES VALIDEES (`paies <mois> <salarie>`), sans qu'aucune ne la ferme : quand toutes se
    /// lisent, l'empreinte de `retenus_valides` ; sinon, celle de chacune telle qu'elle est, sa paie ou la phrase de son
    /// refus (pas ce qu'il porte a part : le chemin d'un fichier change quand la compagnie change de dossier). Elle tient
    /// tant que rien ne change, et casse des qu'une de ces paies change, qu'elle se lise ou non.
    fn empreinte_des_valides(&self) -> R<socle::fichiers::Empreinte> {
        let (_, valides) = self.engagements.as_ref().map_err(Clone::clone)?;
        let paies: Vec<R<Arc<PaieEcrite>>> = valides.iter().map(|(_, _, e)| e.paie()).collect();
        if paies.iter().all(Result::is_ok) {
            return empreinte_des_paies(&paies.into_iter().collect::<R<Vec<_>>>()?, &[]);
        }
        let lues: Vec<Result<(&FormeDePaie<Avis>, &Option<crate::conges::Avant>), &str>> =
            paies.iter().map(|p| p.as_ref().map(|p| (&p.paie, &p.conges_avant)).map_err(|e| e.phrase.as_str())).collect();
        Ok(socle::fichiers::Empreinte::des_octets(socle::ecriture::json_en_ligne(&lues).as_bytes()))
    }

    /// Ce que la lecture `lecture` des `retenus` note au registre du calcul qui la lit : leur empreinte, sauf d'un mois
    /// sans saisie ni versement retenu.
    fn notes(&self, lecture: LectureDatee<IdSalarie, droit::missions::LieuDeMission>, retenus: &Retenus) -> R<Vec<(CleLue, ValeurLue)>> {
        if self.engagements.as_ref().map_err(Clone::clone)?.0.is_some() || !retenus.1.is_empty() {
            return Ok(vec![(CleLue::Datee(lecture), ValeurLue::Empreinte(self.empreinte(retenus)?))]);
        }
        Ok(Vec::new())
    }

    /// LES PAIES QUE LA LECTURE `lecture` RETIENT (`retenus`), avec ce qu'elle note : celles de ses engagements, relues
    /// (`relues`), puis celles de ses versements (`VersementDeRappels::en_paie`, sur la derniere paie de leur contrat).
    fn lue(&self, compagnie: &crate::variables::VariablesDeLaCompagnie, relues: &BTreeMap<RangDansLeMois, R<Paie>>, lecture: LectureDatee<IdSalarie, droit::missions::LieuDeMission>, retenus: R<Retenus>) -> R<crate::variables::LectureDuPasse<Paie>> {
        let retenus = retenus?;
        let mut notes = self.notes(lecture, &retenus)?;
        let mut paies = Vec::new();
        for (i, _, _) in &retenus.0 {
            paies.push(relues.get(i).cloned().ok_or_else(|| refus("la relecture du mois n'a pas cette paie"))??);
        }
        for (o, fait) in &retenus.1 {
            let (base, siennes) = derniere_paie(&self.ctx, compagnie, o, self.mois)?;
            notes.extend(siennes);
            paies.push(fait.en_paie(&base, self.mois));
        }
        Ok(crate::variables::LectureDuPasse { paies, notes })
    }

    /// LE PASSE DE CE MOIS (`variables::PasseDUnMois`) : chaque paie validee relue telle qu'elle a ete validee
    /// (`Valide::paie`, une fois), puis chaque lecture qui s'en tire, avec ce qu'elle note.
    fn passe(&self, compagnie: &crate::variables::VariablesDeLaCompagnie) -> crate::variables::PasseDUnMois {
        let mut relues = BTreeMap::new();
        if let Ok((Some(saisie), valides)) = &self.engagements {
            for (i, v, e) in valides {
                let relue = e.paie().and_then(|e| Valide { en_cours: Some((self.mois, e)), ..v.clone() }.paie(&self.ctx, compagnie, &saisie.0, *i));
                relues.insert(*i, relue);
            }
        }
        let salarie = self.salarie.clone();
        let validees = self.lue(compagnie, &relues, LectureDatee::Paies { mois: self.mois, salarie: salarie.clone() }, self.retenus_valides());
        let regularisees = self.lue(compagnie, &relues, LectureDatee::PaiesRegularisees { mois: self.mois, salarie: salarie.clone() }, self.retenus_regularises());
        let intermittentes = self.lue(compagnie, &relues, LectureDatee::PaiesIntermittentes { mois: self.mois, salarie: salarie.clone() }, self.retenus_intermittents());
        let versees = match &validees {
            Ok(v) => self.versees(v),
            Err(e) => Err(e.clone()),
        };
        crate::variables::PasseDUnMois { validees, versees, regularisees, intermittentes, relues }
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
    /// Le calcul qui les lit note l'empreinte des paies reprises (`reprises <mois> <salarie>`) comme celle des validees
    /// (`paies <mois> <salarie>`) : une paie reprise qui change (un reimport, un bulletin qui complete une paie de DSN, une
    /// ligne rattachee) fait recalculer ses mois qui l'ont lue.
    ///
    /// CE QUI EST DEJA PAYE ICI N'EST PAS REPRIS (`IdentiteDePaie::payee_par`) : une paie reprise qu'une paie validee ici
    /// paie aussi n'est pas lue ; la paie d'ici fait foi.
    fn versees(&self, validees: &crate::variables::LectureDuPasse<Paie>) -> R<crate::variables::LectureDuPasse<PaieAnterieure>> {
        let reprises = self.reprises.as_ref().map_err(Clone::clone)?;
        let mut notes = validees.notes.clone();
        notes.push((CleLue::Datee(LectureDatee::Reprises { mois: self.mois, salarie: self.salarie.clone() }), ValeurLue::Empreinte(crate::importe::empreinte_de(reprises))));
        let ici: Vec<IdentiteDePaie> = validees.paies.iter().map(IdentiteDePaie::d_une_paie).collect();
        let a_lire = reprises.iter().filter(|r| {
            let piece = IdentiteDePaie::d_une_piece(self.salarie.clone(), r.numero.clone(), r.paie.periode);
            !ici.iter().any(|i| piece.payee_par(i))
        });
        let mut paies: Vec<PaieAnterieure> = validees.paies.iter().cloned().map(PaieAnterieure::Validee).collect();
        paies.extend(a_lire.cloned().map(PaieAnterieure::Reprise));
        Ok(crate::variables::LectureDuPasse { paies, notes })
    }

    /// La paie relue de l'engagement `o` (sa place) dans ce mois, telle qu'elle a ete validee, prise au passe du mois
    /// (`passe`, ou elle s'est relue une fois), avec ce que note qui la lit (`derniere_paie`) : les cartes de ce salarie
    /// dans la saisie du mois (`saisie <mois> <salarie>`), et ses paies validees du mois (`paies <mois> <salarie>`), qu'une
    /// paie recalculee change sans que la saisie change. Seule la paie de `o` refuse : une autre paie du salarie ce mois
    /// qui ne se lit pas compte dans la note par son refus (`empreinte_des_valides`).
    fn relue_de(&self, passe: &crate::variables::PasseDUnMois, o: &Objet) -> R<Option<(Paie, Vec<(CleLue, ValeurLue)>)>> {
        let (saisie, valides) = self.engagements.as_ref().map_err(Clone::clone)?;
        let saisie = saisie.as_ref().ok_or_else(|| socle::echec::paie_illisible("engagements"))?;
        let Some((i, _, _)) = valides.iter().find(|(_, v, _)| v.objet().place == o.place) else { return Ok(None) };
        let paie = passe.relues.get(i).cloned().ok_or_else(|| refus("la relecture du mois n'a pas cette paie"))??;
        let notes = vec![
            (stock::cle_de_saisie(self.mois, Some(&self.salarie)), ValeurLue::Saisie(stock::empreinte_de_saisie(&saisie.0, Some(&self.salarie)))),
            (CleLue::Datee(LectureDatee::Paies { mois: self.mois, salarie: self.salarie.clone() }), ValeurLue::Empreinte(self.empreinte_des_valides()?)),
        ];
        Ok(Some((paie, notes)))
    }
}

/// LES PAIES VALIDEES DE `mois` DU SALARIE `salarie` QUI SE REGULARISENT SUR L'ANNEE (`droit::plafond::se_regularise`),
/// telles que les relit la regularisation du plafond (`conges::plafonds_des_mois_anterieurs`) : seules entrent dans un
/// cumul les paies qui se regularisent (BOSS, assiette generale, § 1250 : l'artiste n'en est pas). Elles se choisissent
/// sur le statut de leur paie, ecrite ou calculee, ou d'avance quand elle ne se calcule pas (`se_regularise_d_avance`) :
/// une paie d'artiste n'y entre pas, et son refus ne ferme pas celles qui se regularisent ; une paie qui se regularise et
/// ne se lit pas refuse, elle seule. La lecture notee est la leur (`paies-regularisees <mois> <salarie>`) ; ce qu'elle vaut se
/// tire des paies ecrites, sans relecture.
///
/// LES VERSEMENTS DE RAPPELS VALIDES DE `mois` DES CONTRATS FINIS DU SALARIE en sont aussi : ce sont des « sommes dues au
/// titre des périodes de travail » de l'annee (CSS R. 242-2, II), que la masse compte comme les rappels d'une paie
/// (`calcul::ajouter_a_l_annee`, qui ecarte ceux d'un artiste par le statut de leur paie).
pub fn empreinte_des_paies_validees_regularisees(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<socle::fichiers::Empreinte> {
    let lu = lu_du_mois(ctx, compagnie, mois, salarie)?;
    lu.empreinte(&lu.retenus_regularises()?)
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

/// L'empreinte des paies validees de `mois` telles qu'un calcul les lit (`variables::VariablesDUnePaie::validees`) : celles du salarie `salarie`
/// (la cle de sa fiche), une paie qui ne se lit pas comptant par son refus (`LuDUnMois::empreinte_des_valides`), ou
/// toutes avec `None` (ce que la DSN du mois declare), ou ce qui ne se lit pas se refuse.
pub fn empreinte_des_paies_validees(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: Option<&IdSalarie>) -> R<socle::fichiers::Empreinte> {
    match salarie {
        Some(s) => {
            lu_du_mois(ctx, compagnie, mois, s)?.empreinte_des_valides()
        }
        None => empreinte_des_paies(&leurs_paies(ctx, compagnie, mois, &engagements_valides_du_mois(&*stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?, mois, None, EN_VALIDATION.with(|e| e.borrow().0.clone()).as_deref())?)?, &[]),
    }
}

/// LES PAIES VALIDEES DE `mois` DU SALARIE `salarie` DONT LE CONTRAT N'EST PAS PAYE AU MOIS (ses contrats d'intermittent),
/// telles que les relit l'annee de sa retraite complementaire (`conges::retraite_des_mois_anterieurs`) : une paie d'un
/// CDI du meme salarie n'y entre pas, et son refus ne ferme pas celle d'un intermittent. Les
/// versements de rappels valides de `mois` de ses contrats d'intermittent finis en sont aussi : leurs rappels sont des
/// remunerations de l'annee (`calcul::ajouter_a_la_retraite_de_l_annee`). Ce que vaut leur lecture
/// (`paies-intermittentes <mois> <salarie>`), tire des paies ecrites, sans relecture.
pub fn empreinte_des_paies_validees_intermittentes(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<socle::fichiers::Empreinte> {
    let lu = lu_du_mois(ctx, compagnie, mois, salarie)?;
    lu.empreinte(&lu.retenus_intermittents()?)
}

/// Ce qu'un calcul lit des paies validees `paies` d'un autre mois : chaque paie, et le compteur de conges avant son mois ;
/// puis, quand il y en a, ce que les versements de rappels valides `versements` ont ecrit (une lecture sans versement
/// garde l'empreinte qu'elle avait sans eux).
fn empreinte_des_paies(paies: &[Arc<PaieEcrite>], versements: &[(Objet, crate::rappel::VersementDeRappels)]) -> R<socle::fichiers::Empreinte> {
    let lues: Vec<(&FormeDePaie<Avis>, &Option<crate::conges::Avant>)> = paies.iter().map(|p| (&p.paie, &p.conges_avant)).collect();
    let mut texte = socle::ecriture::json_en_ligne(&lues);
    if !versements.is_empty() {
        let faits: Vec<&crate::rappel::VersementDeRappels> = versements.iter().map(|(_, f)| f).collect();
        texte.push_str(&socle::ecriture::json_en_ligne(&faits));
    }
    Ok(socle::fichiers::Empreinte::des_octets(texte.as_bytes()))
}

thread_local! {
    /// Les engagements en cours de validation (leur place) et les paies deja calculees de leurs mois, sous le numero de
    /// cet etat : chaque changement en prend un neuf, qu'aucun autre etat ne reprend (`ETATS_DE_LA_VALIDATION`) ; 0 hors
    /// d'une validation. Ce que le geste a lu d'un mois sous un etat ne se sert qu'a lui (`cle_du_mois`).
    static EN_VALIDATION: RefCell<(Option<Validations>, u64)> = const { RefCell::new((None, 0)) };
}

/// Les numeros des etats d'une validation deja pris (`EN_VALIDATION`).
static ETATS_DE_LA_VALIDATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Les engagements en cours de validation (leur place) et les paies deja calculees de leurs mois.
type Validations = Vec<(stock::PlaceEcrite, BTreeMap<Mois, Arc<PaieEcrite>>)>;

/// La validation en cours devient `neuve`, sous un numero neuf (0 sans validation) ; rend celle d'avant, et son numero.
fn changer_la_validation(neuve: Option<Validations>) -> (Option<Validations>, u64) {
    let etat = match neuve {
        Some(_) => ETATS_DE_LA_VALIDATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        None => 0,
    };
    EN_VALIDATION.with(|e| e.replace((neuve, etat)))
}

/// UNE VALIDATION EN COURS : les mois d'un engagement se calculent du premier au dernier, et chacun lit ceux d'avant
/// (`passe_du_mois`) tels qu'elle vient de les calculer. Elle se ferme quand elle tombe : celle d'avant revient, sous
/// son numero.
struct EnValidation((Option<Validations>, u64));

impl EnValidation {
    fn ouvrir(o: &Objet) -> EnValidation {
        EnValidation(changer_la_validation(Some(vec![(o.place, BTreeMap::new())])))
    }

    /// La paie de `mois` que l'engagement de la validation en cours vient de calculer : un etat neuf.
    fn calculee(&self, mois: Mois, paie: &PaieEcrite) {
        let mut v = EN_VALIDATION.with(|e| e.borrow().0.clone());
        if let Some((_, paies)) = v.as_mut().and_then(|v| v.last_mut()) {
            paies.insert(mois, Arc::new(paie.clone()));
        }
        changer_la_validation(v);
    }

    /// Les paies que l'engagement de la validation en cours a calculees.
    fn paies(&self) -> BTreeMap<Mois, Arc<PaieEcrite>> {
        EN_VALIDATION.with(|e| e.borrow().0.iter().flatten().last().map(|(_, paies)| paies.clone()).into_iter().flatten().collect())
    }
}

impl Drop for EnValidation {
    fn drop(&mut self) {
        EN_VALIDATION.with(|e| *e.borrow_mut() = (self.0 .0.take(), self.0 .1));
    }
}

thread_local! {
    /// Le mois du calcul de l'ecran en cours, et les engagements qu'il calcule comme leur validation
    /// (`CommeALaValidation`) : pour chacun, sa place, que sa carte porte (`saisie::Carte::place`), et les paies de ses
    /// mois d'avant telles que sa validation les calculera, ou le refus de leur calcul, que seule sa carte rend.
    static A_L_ECRAN: RefCell<Option<(Mois, Vec<(stock::PlaceEcrite, R<BTreeMap<Mois, Arc<PaieEcrite>>>)>)>> = const { RefCell::new(None) };
}

/// UN ENGAGEMENT EN SAISIE SE CALCULE POUR L'ECRAN COMME SA VALIDATION LE CALCULERA, ET POUR LUI SEUL : le calcul de
/// `mois` calcule les mois d'avant de chaque engagement de sa saisie commence avant `mois` et encore en saisie, tels que
/// sa validation les calculerait (`calculer`, du premier au dernier, comme `paies_a_valider`, sous `EnValidation` : ni
/// un autre engagement en saisie, ni les mois d'avant d'un autre n'y comptent) ; seul le calcul de sa carte les lit
/// (`pour_la_carte`), si bien que l'indemnite de conges montree est celle qui sera retenue. Ce qui n'est pas valide
/// n'existe pas pour un autre engagement : ni le calcul d'une autre carte, ni un autre mois ne le lisent, et ce qui lui
/// manque ne fait refuser que sa carte. Rien ne s'ecrit. Pendant une validation, rien de plus : elle tient deja ses mois.
/// Un engagement valide se calcule de meme dans les mois d'apres le present, qui n'ont pas encore sa paie ; ses mois
/// ecrits se lisent tels qu'ils sont (`engagements_valides_du_mois`).
pub(crate) struct CommeALaValidation {
    avant: Option<Option<(Mois, Vec<(stock::PlaceEcrite, R<BTreeMap<Mois, Arc<PaieEcrite>>>)>)>>,
}

impl CommeALaValidation {
    /// Ouvert pour la saisie `data` du calcul : seuls ses engagements se calculent, ceux dont une carte de `data` porte la
    /// place (`saisie::Carte::place`), que la saisie soit l'ecran entier ou une partie de ses cartes ; un engagement
    /// que la saisie du calcul ne porte pas n'y compte pour rien, ni un engagement retire, ni un engagement dont tous les
    /// mois sont repris d'un ancien logiciel (`importe_seul`) : ce passe-la ne se rejoue pas. Hors d'une validation, il remplace, tant qu'il vit, ce
    /// qu'un calcul qui l'englobe avait pose, meme quand il n'a rien a calculer : un calcul d'un autre mois ne lit que
    /// les siens.
    pub(crate) fn ouvrir(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois) -> R<CommeALaValidation> {
        if EN_VALIDATION.with(|e| e.borrow().0.is_some()) {
            return Ok(CommeALaValidation { avant: None });
        }
        let mois = data.mois;
        let present = mois_present(ctx);
        let de_la_saisie: Vec<stock::PlaceEcrite> = data.engagements.iter().filter_map(|c| c.place).collect();
        let mut calcules = Vec::new();
        for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)? {
            let ecrite = o.carte();
            if o.fichier >= mois || (o.est_valide() && mois <= present) || o.importe_seul() || o.est_non_actif() || ecrite.salarie.is_none() || ecrite.debut_lu().is_none() || !de_la_saisie.contains(&o.place) {
                continue;
            }
            let en_cours = EnValidation::ouvrir(&o);
            let paies = (|| -> R<BTreeMap<Mois, Arc<PaieEcrite>>> {
                for m in o.mois_couverts(mois)?.into_iter().filter(|m| *m < mois) {
                    if o.est_valide() && (m <= present || crate::paies::presente(&ctx.racine, &o, m)?.is_some()) {
                        continue;
                    }
                    let p = calculer(ctx, compagnie, &o, m)?;
                    en_cours.calculee(m, &p);
                }
                Ok(en_cours.paies())
            })();
            calcules.push((o.place, paies));
        }
        Ok(CommeALaValidation { avant: Some(A_L_ECRAN.with(|e| e.replace(Some((mois, calcules))))) })
    }
}

impl Drop for CommeALaValidation {
    fn drop(&mut self) {
        if let Some(avant) = self.avant.take() {
            A_L_ECRAN.with(|e| *e.borrow_mut() = avant);
        }
    }
}

/// LE CALCUL DE LA CARTE `carte` DE LA SAISIE DE `mois`, COMME SA VALIDATION LE FERA (`CommeALaValidation`) : tant que
/// le garde rendu vit, les mois d'avant de son engagement (celui de sa place portee, `saisie::Carte::place`) se lisent
/// comme ceux d'un engagement en cours de validation (`EN_VALIDATION`), et eux seuls. `None` : une validation est en
/// cours (elle tient ses mois), ou la carte n'a aucun mois d'avant a calculer (une carte neuve, que rien d'ecrit ne
/// porte, ou un engagement valide de ce mois). Refus : un de ses mois d'avant ne se calcule pas (sans lui, l'indemnite
/// montree ne serait pas celle de sa validation) : c'est le refus de sa carte, comme tout ce qui la fait refuser.
pub(crate) fn pour_la_carte(mois: Mois, carte: &crate::saisie::Carte) -> R<Option<impl Drop>> {
    if EN_VALIDATION.with(|e| e.borrow().0.is_some()) {
        return Ok(None);
    }
    let Some(place) = carte.place else { return Ok(None) };
    let sien = A_L_ECRAN.with(|e| e.borrow().as_ref().filter(|(m, _)| *m == mois).and_then(|(_, v)| v.iter().find(|(p, _)| *p == place).map(|(_, paies)| paies.clone())));
    let Some(paies) = sien else { return Ok(None) };
    let paies = paies?;
    Ok(Some(EnValidation(changer_la_validation(Some(vec![(place, paies)])))))
}

/// LES CARTES VALIDES DE `salarie` DANS L'ECRAN DE `mois`, telles que sa saisie les dit, sans rien calculer : un
/// engagement en cours de validation (`EN_VALIDATION`, et celui dont `pour_la_carte` calcule la carte comme sa
/// validation) y compte valide, comme son calcul le compte. La lecture se note (`saisie <mois> <salarie>`, son empreinte comptant
/// valides ces engagements, celle que la saisie aura une fois la validation ecrite) : qu'une de ces cartes change, la paie
/// qui les a lues se recalcule.
pub(crate) fn cartes_validees(stock: &stock::Stock, mois: Mois, salarie: &IdSalarie) -> R<Vec<crate::saisie::Carte>> {
    let Some(s) = stock.vue_et_empreinte(mois)? else { return Ok(Vec::new()) };
    let en_cours: Vec<stock::PlaceEcrite> = EN_VALIDATION.with(|e| e.borrow().0.iter().flatten().map(|(p, _)| *p).collect());
    let mut vue = s.0.clone();
    if !en_cours.is_empty() {
        for (i, o) in RangDansLeMois::de_chacun(stock.du_mois(mois)?) {
            if !en_cours.contains(&o.place) {
                continue;
            }
            if let Some(c) = i.dans_mut(&mut vue.engagements).filter(|c| c.valide.is_none()) {
                c.valide = Some(crate::saisie::Validee::default());
            }
        }
    }
    socle::fichiers::noter_lecture(&stock::cle_de_saisie(mois, Some(salarie)), ValeurLue::Saisie(stock::empreinte_de_saisie(&vue, Some(salarie))));
    Ok(vue.engagements.into_iter().filter(|c| c.valide.is_some() && c.salarie.as_ref() == Some(salarie)).collect())
}

/// LES DEBUTS DES CONTRATS PAYES AU MOIS DU SALARIE `salarie` (la cle de sa fiche) DONT LA PAIE DE `mois` EST ECRITE,
/// lus sur leur carte, sans rien calculer : ce que le compteur de conges lit du mois meme d'une paie quand aucun mois
/// d'avant n'a la paie d'un contrat paye au mois (`conges::compte_sans_la_reprise`). Une paie qui n'est pas ecrite n'y
/// entre pas : la calculer ici referait le calcul qui la demande.
pub(crate) fn debuts_des_paies_ecrites(ctx: &Contexte, mois: Mois, salarie: &IdSalarie) -> R<Vec<Jour>> {
    let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let en_cours = EN_VALIDATION.with(|e| e.borrow().0.clone());
    let mut debuts = Vec::new();
    for (_, v) in engagements_valides_du_mois(&stock, mois, Some(salarie), en_cours.as_deref())? {
        let carte = v.objet().carte();
        if carte.mensuelle()? && v.paie_ecrite(&ctx.racine, mois)?.is_some() {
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
fn engagements_valides_du_mois(stock: &stock::Stock, mois: Mois, salarie: Option<&IdSalarie>, en_cours: Option<&[(stock::PlaceEcrite, BTreeMap<Mois, Arc<PaieEcrite>>)]>) -> R<Vec<(RangDansLeMois, Valide)>> {
    let mut out = Vec::new();
    for (i, o) in RangDansLeMois::de_chacun(stock.du_mois(mois)?) {
        if salarie.is_some_and(|s| o.carte().salarie.as_ref() != Some(s)) {
            continue;
        }
        let v = match en_cours.into_iter().flatten().find(|(p, paies)| o.place == *p && (paies.contains_key(&mois) || !o.est_valide())) {
            Some((_, paies)) => {
                let Some(p) = paies.get(&mois) else { continue };
                let mut lue = o.clone();
                lue.brut_mut().valide = Some(stock::Validation { le: maintenant(), version: None, saisie: None });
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

/// La paie de `mois` de chacun des engagements `valides`, dans leur ordre : ecrite, ou calculee d'un seul calcul pour
/// celles que leur mois n'a pas encore ecrites (`calculer_les_rangs`, comme `ecrite`).
fn leurs_paies(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, valides: &[(RangDansLeMois, Valide)]) -> R<Vec<Arc<PaieEcrite>>> {
    let ecrites: Vec<Option<Arc<PaieEcrite>>> = valides.iter().map(|(_, v)| v.paie_ecrite(&ctx.racine, mois)).collect::<R<_>>()?;
    let a_calculer: Vec<RangDansLeMois> = valides.iter().zip(&ecrites).filter(|(_, p)| p.is_none()).map(|((i, _), _)| *i).collect();
    let mut calculees = match a_calculer.is_empty() {
        true => Vec::new(),
        false => calculer_les_rangs(ctx, compagnie, mois, &a_calculer)?,
    }
    .into_iter();
    ecrites
        .into_iter()
        .map(|p| match p {
            Some(p) => Ok(p),
            None => calculees.next().map(Arc::new).ok_or_else(|| refus("le calcul du mois n'a pas cette paie")),
        })
        .collect()
}

/// Les numeros des documents de chaque engagement valide de `mois`, au meme rang que `validees_du_mois` : le numero de
/// son bulletin, le premier N CE de son certificat, et le bulletin que sa paie rectifie, tels que la paie ecrite les porte.
pub fn numeros_des_documents(ctx: &Contexte, mois: Mois, departs: &Departs) -> R<Vec<NumerosEcrits>> {
    tels_qu_ecrits(ctx, mois, departs)?
        .iter()
        .filter_map(Etat::valide)
        .map(|v| {
            let p = v.paie_ecrite(&ctx.racine, mois)?;
            Ok(NumerosEcrits { bulletin: p.as_ref().and_then(|p| p.bulletin.clone()), premier_ce: p.as_ref().and_then(|p| p.ce), rectifie: p.as_ref().and_then(|p| p.rectifie.clone()) })
        })
        .collect()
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
    RangDansLeMois::du_premier(&crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(mois)?, |x| x.place == o.place)
        .ok_or_else(|| socle::refus!("{} ne touche pas {}", qui_de(ctx, o), mois))
}

/// Le prelevement a la source de la paie `p`, au taux que la DGFiP a transmis et qui vaut le jour de son paiement
/// (`droit::pas::taux_dgfip`), sinon a la grille de l'article 204 H ; `None` pour un mois sans paie. Un bareme sans
/// grille refuse le calcul : un prelevement ne se devine pas (regle 1), et aucun document ne le calcule a la place.
pub(crate) fn prelevement(ctx: &Contexte, p: &Paie) -> R<Option<droit::pas::Versement>> {
    let e = &p.engagement;
    if p.sans_paie() {
        return Ok(None);
    }
    let fin = e.periode_payee()?.fin();
    let taux = droit::pas::taux_dgfip(ctx, &p.salarie.id, Some(e.date_du_versement()?), Some(e.mois))?;
    let bareme = ctx.bareme(&fin.mois_civil().premier_jour())?;
    let court = droit::natures::contrat_court(&*e.nat()?, &e.contrat(), fin)?;
    Ok(Some(droit::pas::du_versement(taux.as_ref(), &bareme, assiette_du_pas(p)?, Some(fin), court, droit::pas::ZONE_DEFAUT)?))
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

/// L'IMPOT PRELEVE SUR LA PAIE `p` AU TAUX `taux` que son bulletin imprime (une paie importee, que ce moteur refait :
/// `ecarts::calculee`) : le taux transmis par la DGFiP s'applique tel quel a l'assiette de la paie
/// (`droit::pas::au_taux_transmis`), comme celui d'une paie validee.
pub fn prelevement_au_taux_imprime(p: &Paie, taux: droit::pas::TauxDePas) -> R<Montant> {
    Ok(droit::pas::au_taux_transmis(taux, assiette_du_pas(p)?).1)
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
///   prelevement initialement utilise » : `taux_origine`, le taux du versement declare (S21.G00.56.006). Sans lui, pas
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

/// La paie de l'engagement `o` pour `mois`, calculee maintenant : `{"paie", "fiches", "pas", "empreinte"}`.
pub(crate) fn calculer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, mois: Mois) -> R<PaieEcrite> {
    let i = rang_dans(ctx, o, mois)?;
    calculer_les_rangs(ctx, compagnie, mois, &[i])?.pop().ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))
}

/// UNE PAIE VALIDEE GARDE CE QU'ELLE A PAYE D'INDEMNITE KILOMETRIQUE (`crate::kilometres_au_bareme`) : le calcul qui la
/// refait lit les lignes de sa paie ecrite du mois. Pose, sur chaque carte validee de `cartes` que `garder` retient, les
/// lignes de la paie ecrite de `mois` de son engagement (`saisie::Validee::paie_ecrite`) : l'objet de `objets` (ceux du
/// mois, `Stock::du_mois`) qui a son salarie et son numero de contrat, la cle de ce qui est parti. La validation
/// (`calculer_les_rangs`) et l'ecran (`avec_les_paies_ecrites`) la lisent par ce seul chemin. Une carte validee porte
/// toujours son numero, et son engagement est parmi les objets du mois : l'un ou l'autre qui manque se refuse. Celle dont
/// l'engagement n'a pas de paie ecrite du mois (un mois d'apres le present) n'en a pas : son taux se lit du bareme.
pub(crate) fn poser_les_paies_ecrites(racine: &Path, mois: Mois, objets: &[Objet], cartes: &mut [Carte], garder: impl Fn(&Carte) -> bool) -> R<()> {
    for e in cartes.iter_mut() {
        if e.valide.is_none() || !garder(e) {
            continue;
        }
        let numero = e.numero.clone().ok_or_else(|| socle::fichiers::absent("numero d'un engagement valide"))?;
        let o = objets
            .iter()
            .find(|o| o.carte().salarie == e.salarie && o.carte().numero.as_ref() == Some(&numero))
            .ok_or_else(|| refus(format!("{} : l'engagement valide {} n'est pas parmi ceux du mois.", mois, numero)))?;
        let paie = crate::paies::presente(racine, o, mois)?.map(|p| p.paie.engagement.lignes.clone());
        if let Some(v) = e.valide.as_mut() {
            v.paie_ecrite = paie;
        }
    }
    Ok(())
}

/// La saisie `data` telle que l'ecran la calcule : chaque carte validee avec les lignes de sa paie ecrite du mois, comme
/// sa validation la refait (`poser_les_paies_ecrites`). La vue du mois (`Stock::vue_du_mois`) ne les porte pas.
#[cfg(feature = "ecran")]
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
/// chacune `{"paie", "fiches", "saisie_du_mois", "pas", "empreinte"}`, dans l'ordre de `rangs`, avec l'empreinte de ce
/// dont son calcul depend.
///
/// UNE PAIE ECRITE NE LIT QUE DES ENGAGEMENTS VALIDES : le calcul se fait sur les engagements valides du mois et ceux
/// de `rangs`, comptes comme valides (`stock::empreinte_de_saisie` ne compte que ceux-la) ; un engagement en saisie
/// n'entre ni dans le calcul ni dans l'empreinte d'une paie ecrite. DES AUTRES ENGAGEMENTS DU MOIS, ELLE NE LIT QUE CEUX
/// DE SON SALARIE : le calcul ne prend qu'eux, et ce qui refuse la paie d'un salarie n'empeche pas celle d'un autre.
fn calculer_les_rangs(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, mois: Mois, rangs: &[RangDansLeMois]) -> R<Vec<PaieEcrite>> {
    let ctx = &ctx.du_mois(mois)?;
    let (data, places, salaries, objets) = saisie_des_rangs(&ctx.racine, &*stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?, mois, rangs)?;
    let (calculees, mut entrees) = empreinte::suivre(ctx, || {
        let s = crate::charger_donnees(ctx, compagnie, &data, crate::LectureDesCartes::Saisie)?;
        rangs
            .iter()
            .map(|i| {
                let j = *places.get(i).ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))?;
                let mut p = s.paies.get(j).cloned().ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))?;
                let o = i.dans(&objets).ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))?;
                let carte = data.engagements.get(j).ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))?;
                p.ecrire().rappels = rappels_verses(ctx, compagnie, o, mois, carte)?;
                let p = &p;
                let conges = crate::conges::compteur_ecrit(ctx, compagnie, p, mois)?;
                let (salarie, spectacle) = (&p.engagement.salarie, p.engagement.spectacle.as_ref());
                let fin = p.engagement.periode_payee()?.fin();
                let config = empreinte::configuration(ctx, &fin, salarie, spectacle.map(|s| s.as_str()))?;
                let entree_fiches = empreinte::fiches(ctx, mois, salarie, spectacle)?;
                Ok((relire::ecrire(p)?, relire::FichesDuCalcul::de(p)?, prelevement(ctx, p)?, conges, fin, config, entree_fiches))
            })
            .collect::<R<Vec<_>>>()
    })?;
    // DES AUTRES ENGAGEMENTS DE SON MOIS, UNE PAIE NE LIT QUE CEUX DE SON SALARIE (`calcul::dfs_deja_deduite`, sur
    // `precedentes`). Des autres mois, elle ne lit que les paies
    // de son salarie (`paies <mois> <salarie>`, `reprises <mois> <salarie>`) : le calcul du mois les a lues pour tous.
    entrees.remove(&stock::cle_de_saisie(mois, None));
    let mois_lu = mois_lu(&data);
    calculees
        .into_iter()
        .zip(salaries)
        .map(|((paie, fiches, pas, conges, fin, config, (cle_fiches, entree_fiches)), salarie)| {
            let regles = empreinte::regles(ctx, &fin)?;
            let mut siennes = entrees.clone();
            // Les paies, les mensuels et le taux de PAS d'un autre salarie ne sont pas de son calcul.
            siennes.retain(|k, _| !matches!(k, CleLue::Datee(LectureDatee::Paies { salarie: autre, .. } | LectureDatee::PaiesAuMois { salarie: autre, .. } | LectureDatee::PaiesIntermittentes { salarie: autre, .. } | LectureDatee::PaiesRegularisees { salarie: autre, .. } | LectureDatee::Reprises { salarie: autre, .. } | LectureDatee::Affectations { salarie: autre, .. } | LectureDatee::Mensuels { salarie: autre, .. } | LectureDatee::Pas { salarie: autre, .. }) if *autre != salarie));
            siennes.insert(stock::cle_de_saisie(mois, Some(&salarie)), ValeurLue::Saisie(stock::empreinte_de_saisie(&data, Some(&salarie))));
            siennes.insert(cle_fiches, entree_fiches);
            let (conges, conges_avant) = conges.unzip();
            Ok(PaieEcrite {
                paie,
                fiches,
                saisie_du_mois: mois_lu.clone(),
                empreinte: empreinte::ecrite(&siennes, &regles, &config),
                pas,
                conges,
                conges_avant,
                bulletin: None,
                ce: None,
                rectifie: None,
                recalcul: None,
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
    let salarie = o.carte().salarie.clone().ok_or_else(|| socle::fichiers::absent("salarie"))?;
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
            (Some(n), _) => crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, n)
                .ok_or_else(|| nomme(socle::refus!("le contrat n° {} n'est pas un contrat du salarié", n)))?,
        };
        let ctx_r = ctx.du_mois(r).map_err(nomme)?;
        let avant = rappels_verses_avant(&ctx.lu, &o, porteur.is_some_and(|p| p.place == o.place), r, mois)?;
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
fn rappels_verses_avant(lu: &droit::contexte::LuDeLaCompagnie, o: &Objet, porteur: bool, r: Mois, verse: Mois) -> R<Vec<crate::LignePaie>> {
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
/// que porte le contrat (`Stock::du_contrat`).
fn contrat_fini(ctx: &Contexte, trouve: Option<Objet>, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<Objet> {
    let o = trouve
        .filter(Objet::est_valide)
        .ok_or_else(|| socle::refus!("{} : le contrat n° {} n'est pas un contrat validé du salarié. Rien n'est écrit.", ctx.nomme(salarie), numero))?;
    if o.dernier_mois()?.is_none_or(|d| d >= mois) {
        return Err(socle::refus!(
            "{} : le contrat n° {} n'est pas fini avant {} ; ses rappels de salaire se versent sur sa carte de ce mois. Rien n'est écrit.",
            qui_de(ctx, &o),
            numero,
            mois.libelle(Graphie::Accentuee)
        ));
    }
    Ok(o)
}

/// LA DERNIERE PAIE DU CONTRAT FINI `o` AVANT `mois`, telle qu'elle a ete validee : la base de la paie de son versement de
/// rappels (`rappel::VersementDeRappels::en_paie`). Elle se prend au passe de son mois (`passe_du_mois`), relue une fois
/// par geste, avec ce que sa lecture lit (`LuDUnMois::relue_de`), que qui la lit note : le passe d'un autre mois la porte dans
/// ses notes (`LuDUnMois::lue`), les autres lecteurs la notent tout de suite (`derniere_paie_notee`).
fn derniere_paie(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, o: &Objet, mois: Mois) -> R<(Paie, Vec<(CleLue, ValeurLue)>)> {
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

/// La derniere paie du contrat fini `o` avant `mois` (`derniere_paie`), sa lecture notee au registre ouvert.
fn derniere_paie_notee(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, o: &Objet, mois: Mois) -> R<Paie> {
    let (paie, notes) = derniere_paie(ctx, compagnie, o, mois)?;
    for (cle, valeur) in notes {
        socle::fichiers::noter_lecture(&cle, valeur);
    }
    Ok(paie)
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
            format!(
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
    let salarie = o.carte().salarie.clone().ok_or_else(|| socle::fichiers::absent("salarie"))?;
    let contrat = derniere_paie_notee(ctx, compagnie, o, mois)?;
    // Une ligne de rappel dont le mois n'est pas dit ne se calcule pas : la carte se complete.
    if v.lignes.iter().any(|l| l.rappel().is_some_and(|r| r.mois_rappele.is_none())) {
        return Err(socle::echec::cle(
            format!("{} : dire le mois que rappelle chaque rappel de salaire, case « Mois rappelé ».", ctx.nomme(&salarie)),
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
    let fini = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, n).filter(Objet::est_valide).map(|o| o.dernier_mois()).transpose()?.flatten().is_some_and(|d| d < mois);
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
            "{} : le versement des rappels de salaire de {} est validé, il se modifie d'un geste. Rien n'est écrit.",
            qui_de(ctx, &o),
            mois.libelle(Graphie::Accentuee)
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
                "{} : le contrat est fini ; sa carte de {} ne porte que des rappels de salaire d'un mois de ce contrat. Rien n'est écrit.",
                qui_de(ctx, &o),
                mois.libelle(Graphie::Accentuee)
            ));
        }
    }
    // Un versement neuf n'a rien de declare.
    let declares: Vec<_> = avant.into_iter().flat_map(|v| v.declares).collect();
    let neuf = if lignes.is_empty() {
        if !declares.is_empty() {
            return Err(socle::refus!(
                "{} : le versement des rappels de salaire de {} est déclaré ; il ne se vide pas, son montant se met à 0. Rien n'est écrit.",
                qui_de(ctx, &o),
                mois.libelle(Graphie::Accentuee)
            ));
        }
        None
    } else {
        Some(crate::rappel::Versement { lignes, date_paiement, valide: None, declares })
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
    let deja = v.declares.last().is_some_and(|d| d.memes_chiffres(&fait));
    if !deja && crate::rappel::Versement::declare_par(&fait, departs, salarie, numero, mois, None) {
        v.declares.push(fait);
    }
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
/// non) et le versement ecrit. Son identite a l'ecran suit celles des engagements (`cartes_de_l_ecran`).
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
        Ok(Some(fait.en_paie(&derniere_paie_notee(ctx, compagnie, &o, mois)?, mois)))
    }

    /// Le versement tel que la carte `carte` le dit, calcule sans rien ecrire, en paie de son mois : ce que l'ecran montre
    /// d'un versement en saisie. Refus : ce qui manque a son calcul, en le nommant.
    pub fn paie_calculee(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, carte: &crate::saisie::Carte) -> R<Paie> {
        let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&self.salarie, &self.numero), &self.salarie, &self.numero, mois)?;
        let v = crate::rappel::Versement { lignes: carte.lignes().to_vec(), date_paiement: carte.date_paiement, valide: None, declares: Vec::new() };
        let fait = calculer_le_versement(ctx, compagnie, &o, mois, &v)?;
        Ok(fait.en_paie(&derniere_paie_notee(ctx, compagnie, &o, mois)?, mois))
    }
}

/// LES CARTES DE L'ECRAN DE `mois` : ses engagements (`Stock::du_mois`), puis ses versements de rappels de contrats
/// finis (`CarteDeVersement`), et l'identite de chacune, dans cet ordre (`stock::identites_des` : celle d'un versement
/// est son salarie et le debut de son contrat).
pub fn cartes_de_l_ecran(ctx: &Contexte, mois: Mois) -> R<(Vec<Objet>, Vec<CarteDeVersement>, Vec<stock::Identite>)> {
    let stock = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let objets = stock.du_mois(mois)?;
    let mut versements = Vec::new();
    for (salarie, numero, v) in crate::paies::versements_du_mois(&ctx.racine, mois)? {
        let o = contrat_fini(ctx, stock.du_contrat(&salarie, &numero), &salarie, &numero, mois)?;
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
        versements.push(CarteDeVersement { salarie, numero, carte, versement: v });
    }
    let paires = objets
        .iter()
        .map(|o| (o.carte().salarie.clone(), o.carte().debut_lu()))
        .chain(versements.iter().map(|v| (Some(v.salarie.clone()), v.carte.debut)))
        .collect();
    Ok((objets, versements, stock::identites_des(paires)))
}

/// LE VERSEMENT QUE DESIGNE L'IDENTITE `id` dans l'ecran de `mois` (`cartes_de_l_ecran`) ; `None` : elle designe un
/// engagement, ou rien.
pub fn versement_designe(ctx: &Contexte, mois: Mois, id: &stock::Identite) -> R<Option<CarteDeVersement>> {
    let (objets, versements, ids) = cartes_de_l_ecran(ctx, mois)?;
    Ok(ids.iter().position(|x| x == id).and_then(|k| k.checked_sub(objets.len())).and_then(|k| versements.into_iter().nth(k)))
}

/// L'IDENTITE A L'ECRAN DE `mois` DU VERSEMENT DU CONTRAT `numero` DE `salarie` (`cartes_de_l_ecran`).
pub fn identite_du_versement(ctx: &Contexte, mois: Mois, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> R<stock::Identite> {
    let (objets, versements, ids) = cartes_de_l_ecran(ctx, mois)?;
    versements
        .iter()
        .position(|v| &v.salarie == salarie && &v.numero == numero)
        .and_then(|k| ids.into_iter().nth(objets.len() + k))
        .ok_or_else(|| socle::refus!("{} : le versement des rappels de salaire ne se relit pas.", ctx.nomme(salarie)))
}

/// LE VERSEMENT DE RAPPELS DE `mois` DU CONTRAT FINI `numero` DE `salarie` S'EFFACE, tant qu'il n'est pas valide.
/// Refus : un versement valide (il se modifie d'abord) ; un versement qui garde ce que des DSN ont declare (son montant se
/// met a zero).
pub fn retirer_le_versement(ctx: &Contexte, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<()> {
    let o = contrat_fini(ctx, stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    let Some(v) = crate::paies::versement(&ctx.racine, &o, mois)? else { return Ok(()) };
    if v.valide.is_some() || !v.declares.is_empty() {
        return Err(socle::refus!(
            "{} : le versement des rappels de salaire de {} est validé ou déclaré ; il se modifie, et son montant se met à 0. Rien n'est écrit.",
            qui_de(ctx, &o),
            mois.libelle(Graphie::Accentuee)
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
        let Some(fait) = &v.valide else { continue };
        if crate::rappel::Versement::declare_par(fait, departs, &salarie, &numero, mois, Some(porteur)) {
            continue;
        }
        let dernier = v.declares.last();
        if dernier.is_some_and(|d| d.memes_chiffres(fait)) {
            continue;
        }
        if dernier.is_none() && crate::rappel::Versement::une_dsn_l_a_declare(departs, &salarie, &numero, mois, Some(porteur)) {
            return Err(socle::refus!(
                "{} : le versement des rappels de salaire de {} a été déclaré, et ce qui l'a été ne se relit pas dans son entrée. Le signaler au développeur.",
                ctx.nomme(&salarie),
                mois.libelle(Graphie::Accentuee)
            ));
        }
        let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&salarie, &numero), &salarie, &numero, mois)?;
        let base = derniere_paie_notee(ctx, compagnie, &o, mois)?;
        let valide = Valide::de(o).ok_or_else(|| socle::refus!("{} : le contrat n° {} n'est pas validé.", ctx.nomme(&salarie), numero))?;
        out.push(VersementACorriger { valide, le: fait.le, declare: dernier.map(|d| d.en_paie(&base, mois)), present: fait.en_paie(&base, mois) });
    }
    Ok(out)
}

/// LE CONTRAT FINI `numero` DE `salarie` DANS `mois` (`rappel::contrat_fini_au_mois`) : ce que lit le bloc 40 de la DSN
/// de `mois` quand la carte d'un autre contrat du salarie y porte des rappels de salaire de ce contrat fini.
pub fn contrat_fini_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat, mois: Mois) -> R<Paie> {
    let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero), salarie, numero, mois)?;
    Ok(crate::rappel::contrat_fini_au_mois(&derniere_paie_notee(ctx, compagnie, &o, mois)?, mois))
}

/// LES VERSEMENTS DE RAPPELS VALIDES DE `mois`, EN PAIES DE CE MOIS (`rappel::VersementDeRappels::en_paie`) : ce que les
/// etats (`paies_du_mois`) et la DSN du mois lisent a cote des paies des engagements. Un versement en saisie n'y est pas :
/// ce qui n'est pas valide n'est pas paye.
pub fn versements_valides_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois) -> R<Vec<Paie>> {
    let mut out = Vec::new();
    for (salarie, numero, v) in compagnie.versements_du_mois(mois)? {
        let Some(fait) = v.valide else { continue };
        let o = contrat_fini(ctx, crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&salarie, &numero), &salarie, &numero, mois)?;
        out.push(fait.en_paie(&derniere_paie_notee(ctx, compagnie, &o, mois)?, mois));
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
        let i = rang_dans(ctx, o, r)?;
        let (mut data, places, _, _) = saisie_des_rangs(&ctx.racine, &*stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?, r, &[i])?;
        let j = *places.get(&i).ok_or_else(|| refus("le calcul du mois n'a pas cette paie"))?;
        if let Some(e) = data.engagements.get_mut(j) {
            e.rappels_recus = rappels;
        }
        let s = crate::charger_donnees(ctx, compagnie, &data, crate::LectureDesCartes::Saisie)?;
        return s.paies.into_iter().nth(j).ok_or_else(|| refus("le calcul du mois n'a pas cette paie"));
    }
    match crate::importe::Importe::de(o.clone())? {
        Some(imp) if imp.paies().contains_key(&r) => crate::ecarts::calculee(&ctx.lu, ctx.aujourdhui, compagnie, &imp, r, rappels),
        _ => Err(socle::refus!("{} n'est pas un mois que ce contrat a payé", r.libelle(socle::mois::Graphie::Accentuee))),
    }
}

/// LA SAISIE DE `mois` QUE LE CALCUL DES ENGAGEMENTS DE RANGS `rangs` LIT (`calculer_les_rangs`), au stock
/// (`stock`) : la place de chacun dans le calcul, leurs salaries et les engagements du mois.
fn saisie_des_rangs(
    racine: &Path,
    stock: &stock::Stock,
    mois: Mois,
    rangs: &[RangDansLeMois],
) -> R<(crate::saisie::VueDuMois, BTreeMap<RangDansLeMois, usize>, Vec<IdSalarie>, Vec<Objet>)> {
    let mut data = stock.vue_du_mois(mois)?.ok_or_else(|| socle::refus!("{} : aucune saisie", mois))?;
    let mut tous = std::mem::take(&mut data.engagements);
    let salaries: Vec<IdSalarie> =
        rangs.iter().map(|i| i.dans(&tous).and_then(|e| e.salarie.clone()).ok_or_else(|| socle::fichiers::absent("salarie"))).collect::<R<_>>()?;
    let mut gardes = Vec::new();
    // La place, dans le calcul, de chaque engagement du mois qu'il prend.
    let mut places: BTreeMap<RangDansLeMois, usize> = BTreeMap::new();
    let objets = stock.du_mois(mois)?;
    poser_les_paies_ecrites(racine, mois, &objets, &mut tous, |e| e.salarie.as_ref().is_some_and(|s| salaries.contains(s)))?;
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
    Ok((data, places, salaries, objets))
}

/// Deux paies ecrites disent-elles les memes chiffres : tout sauf ce qu'elles disent en mots ? Rien ne se recopie : ce
/// qui est a refaire se compare a chaque lecture de l'etat d'un mois, pour chaque envoi parti.
fn chiffres_egaux(a: &PaieEcrite, b: &PaieEcrite) -> bool {
    egales_sans_avis(&a.paie, &b.paie) && a.pas == b.pas && a.conges_sans_avis() == b.conges_sans_avis()
}

/// Deux paies egales hors de leurs avertissements, ceux de leurs periodes compris, et hors de la part que l'abattement de
/// la CSG a abattue (`calcul::Contenu::part_abattue_csg`) : elle n'est ni payee, ni cotisee, ni declaree, et une paie ecrite
/// avant qu'elle s'ecrive ne la porte pas ; ce qu'elle change dans la paie (l'assiette de la CSG) se compare, lui. Les
/// heures de travail d'une ligne (`LigneBrut::heures_faites`) non plus : le bulletin les dit, une paie ecrite avant
/// qu'elles s'ecrivent ne les porte pas, et ses heures (`heures_annexes`) se comparent. Le detail que les jours des lignes
/// inscrivent au contrat non plus (`LignePaie::sans_le_detail`) : seul le contrat le lit, et il se change par un avenant.
/// Une paie
/// dont aucun montant ne change ne se rectifie pas, et sa paie recalculee s'ecrit avec elle (`rafraichir`). Une ligne de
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
            engagement: crate::paie_ecrite::FormeDEngagement { lignes: p.engagement.lignes.iter().map(crate::ligne::LignePaie::sans_le_detail).collect(), ..p.engagement.clone() },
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

/// Pourquoi la paie a change de `avant` a `apres` : son prelevement seul, une regle datee nouvelle, la saisie d'un autre
/// engagement ou du mois, la paie d'un autre mois, une valeur datee de la compagnie, le code qui calcule (le moteur ou ce
/// qu'il livre), ou la configuration de la compagnie.
///
/// UNE SEULE RAISON, LA MEME QUELLE QUE SOIT L'HEURE DE LA LECTURE. Une paie dont l'empreinte ne tient plus sans qu'un
/// chiffre change renouvelle son empreinte sans rien dire (`rafraichir`) : selon que l'ecran a lu le mois entre deux
/// gestes ou non, l'empreinte ecrite porte deja le code present ou encore l'ancien. Ce que la compagnie a fait (une
/// saisie, une paie d'un autre mois, une valeur datee) dit donc pourquoi avant le code, qui ne se nomme que lorsque rien
/// d'autre n'a change. Une paie que seule une decision de l'editeur change ne passe pas ici : elle attend son recalcul
/// (`RecalculAttendu::de_l_empreinte`).
fn raison(avant: &PaieEcrite, apres: &PaieEcrite) -> R<RaisonDuRecalcul> {
    if egales_sans_avis(&avant.paie, &apres.paie) && avant.conges_sans_avis() == apres.conges_sans_avis() && avant.pas != apres.pas {
        return Ok(RaisonDuRecalcul::TauxDePas);
    }
    let vieilles = &avant.empreinte.regles;
    if let Some(r) = apres.empreinte.regles.iter().filter(|r| !vieilles.contains(r)).max() {
        return Ok(RaisonDuRecalcul::RegleDu(*r));
    }
    let (ea, eb) = (&avant.empreinte.entrees, &apres.empreinte.entrees);
    let changees: Vec<&CleLue> = ea.keys().chain(eb.keys()).filter(|k| ea.get(*k) != eb.get(*k)).collect();
    // Le code a change : le moteur, ou un fichier livre que les deux calculs ont lu. Un fichier livre que seul l'un des
    // deux a lu dit que le calcul a pris un autre chemin (un arret saisi lit le bareme des arrets), pas que le code a change.
    let code = changees.iter().any(|k| matches!(k, CleLue::Moteur) || (empreinte::est_du_code(k) && ea.contains_key(*k) && eb.contains_key(*k)));
    // La saisie dont la paie depend : ce que le mois pose et les engagements de son salarie (`stock::empreinte_de_saisie`),
    // lue des deux cotes ; une saisie que l'une des deux paies n'a pas lue ne dit pas qu'un engagement a change.
    let saisies: Vec<&CleLue> = changees.iter().copied().filter(|k| matches!(k, CleLue::Datee(LectureDatee::Saisie { .. })) && ea.contains_key(*k) && eb.contains_key(*k)).collect();
    let engagements = |e: &BTreeMap<CleLue, ValeurLue>, k: &CleLue| match e.get(k) {
        Some(ValeurLue::Saisie(s)) => Some(s.engagements.clone()),
        _ => None,
    };
    // Les jours de ses engagements valides sur chaque lieu (`affectations <mois> <salarie>`), lus des deux cotes : un autre
    // engagement.
    let affectations = changees.iter().any(|k| matches!(k, CleLue::Datee(LectureDatee::Affectations { .. })) && ea.contains_key(*k) && eb.contains_key(*k));
    if saisies.iter().any(|k| engagements(ea, k) != engagements(eb, k)) || affectations || changees.iter().any(|k| matches!(k, CleLue::Datee(LectureDatee::Mensuels { .. }))) {
        return Ok(RaisonDuRecalcul::AutreEngagement);
    }
    if !saisies.is_empty() {
        return Ok(RaisonDuRecalcul::SaisieDuMois);
    }
    if changees.iter().any(|k| du_magasin_des_imprevus(k)) {
        return Ok(RaisonDuRecalcul::Imprevu);
    }
    // L'indemnite de mission d'un jour a l'etranger que la table livree dit autrement : le code qui calcule.
    if changees.iter().any(|k| matches!(k, CleLue::Datee(LectureDatee::Mission { .. }))) {
        return Ok(RaisonDuRecalcul::CalculCorrige);
    }
    // Les paies d'un autre mois que le calcul lit (conges, cumuls, salaire de reference) : `paies <le mois> <son
    // salarie>`, les validees ; `reprises <le mois> <son salarie>`, celles d'un ancien logiciel.
    let premier = changees.iter().filter_map(|k| match k {
        CleLue::Datee(LectureDatee::Paies { mois, .. } | LectureDatee::PaiesAuMois { mois, .. } | LectureDatee::PaiesIntermittentes { mois, .. } | LectureDatee::PaiesRegularisees { mois, .. } | LectureDatee::Reprises { mois, .. }) => Some(*mois),
        _ => None,
    }).min();
    if let Some(m) = premier {
        return Ok(RaisonDuRecalcul::PaieDUnAutreMois(m));
    }
    // La configuration de la compagnie : une valeur datee de ses fiches qui s'applique, ou son bareme de l'annee
    // (`droit::contexte::surcouche` : ses choix de bareme, qui valent pour toute l'annee). Une paie peut lire celle d'une
    // autre annee que son mois (une ligne de frais datee de decembre dans la paie de janvier).
    let config_avant = &avant.empreinte.configuration;
    let config_nouvelle = apres.empreinte.configuration.iter().filter(|r| !config_avant.contains(r)).max().cloned();
    let annee_du_bareme = changees
        .iter()
        .find_map(|k| match k.chemin() {
            Some(socle::fichiers::CheminLu::Racine(Some(c))) => droit::contexte::annee_de_la_surcouche(c),
            _ => None,
        })
        .map(|an| an.premier_jour());
    if let Some(jour) = config_nouvelle.or(annee_du_bareme) {
        return Ok(RaisonDuRecalcul::RegleDu(jour));
    }
    if code {
        return Ok(RaisonDuRecalcul::CalculCorrige);
    }
    Ok(RaisonDuRecalcul::Configuration)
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

/// Les paies `b` (`{<mois>: <paie ecrite>}`) disent-elles, pour chaque mois de `a`, les memes chiffres, lus sur les memes
/// fiches et la meme saisie du mois ? Un mois que `b` ajoute (un contrat sans terme qui entre dans un mois de plus) ne
/// change rien de ce que disait `a`.
fn memes_chiffres(a: &BTreeMap<Mois, PaieEcrite>, b: &BTreeMap<Mois, PaieEcrite>) -> bool {
    a.iter().all(|(m, p)| b.get(m).is_some_and(|q| chiffres_egaux(p, q) && meme_lu(p, q)))
}

/// LA VERSION QUE PREND LE PRESENT quand la validation `actuelle` de `o` est remplacee le `le` : si un envoi est parti
/// sur elle (`siens`), elle se garde, datee, dans les versions de l'engagement, ses paies sous son numero dans le fichier
/// de leur mois (`paies::garder_la_version`), et le present prend le numero suivant ; sinon le present garde son numero
/// `n`, sans historique.
fn nouvelle_version(racine: &Path, o: &mut Objet, actuelle: &stock::Validation, n: VersionDeLEngagement, siens: &[Depart], le: Moment) -> R<VersionDeLEngagement> {
    if !siens.iter().any(|d| d.version == n) {
        return Ok(n);
    }
    crate::paies::garder_la_version(racine, o, n)?;
    let passee = stock::VersionPassee { version: n, valide_le: actuelle.le, remplacee_le: le, saisie: actuelle.saisie.clone() };
    o.brut_mut().versions.push(passee);
    Ok(n.suivante())
}

/// « VALIDER L'ENGAGEMENT » : l'engagement de rang `rang` dans l'ecran de `mois` ecrit sa saisie telle qu'elle est, et
/// ses paies, une par mois qu'il couvre jusqu'au present (`mois_present`), ou court un contrat sans terme ; un mois
/// d'apres aura la sienne quand il sera le present. Chacune avec son
/// empreinte, dans le fichier de son mois (`paies`) ; une paie de la validation d'avant dont le mois n'est plus couvert
/// s'efface. La paie d'un mois dont les documents sont partis se reprend de la validation d'avant (`precedente`) si la
/// saisie de son mois n'a pas change. Une validation qui change ce qu'un envoi a emporte fait une version
/// (`nouvelle_version`) ; une validation qui ne change rien garde le numero. Refus : un mois qui ne se calcule pas ; rien
/// n'est ecrit : elle s'ecrit dans un brouillon (`stock::Brouillon`), le sien ou celui du geste qui l'a ouvert.
pub fn valider(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, rang: RangDansLeMois, departs: &Departs) -> R<Valide> {
    let brouillon = stock::Brouillon::au_besoin(&ctx.racine);
    let v = valider_dans_le_brouillon(ctx, compagnie, mois, rang, departs)?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(v)
}

/// « Valider l'engagement » (`valider`), un brouillon ouvert.
fn valider_dans_le_brouillon(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, rang: RangDansLeMois, departs: &Departs) -> R<Valide> {
    let racine = &ctx.racine;
    let mut o = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objet_du_mois(mois, rang)?.ok_or_else(|| socle::refus!("{} : pas d'engagement de rang {}", mois, rang))?;
    // Le numero du contrat d'abord : la paie de chaque mois le porte, et le calcul lit l'engagement ecrit.
    let avant = o.clone();
    let le = maintenant();
    crate::numeros::a_la_validation(ctx, &mut o, le, departs)?;
    if o.brut != avant.brut {
        stock::ecrire_a_sa_place(ctx, &mut o)?;
    }
    let siens = ses_departs(&o, departs).to_vec();
    // Une validation qui ne dit pas sa version ou sa saisie (`a_revalider`) ne se reprend pas : celle-ci s'ecrit entiere,
    // en version 1.
    let deja = o.brut.precedente.clone().or_else(|| o.brut.valide.clone());
    let precedente = deja.clone().filter(|p| a_revalider(ctx, &o, stock::Version::Presente(p)).is_none());
    // Les paies de la validation d'avant, sous le numero qu'elle portait.
    let anciennes = if deja.is_some() { crate::paies::presentes(racine, &avant)? } else { BTreeMap::new() };
    let gardees = if precedente.is_some() { anciennes.clone() } else { BTreeMap::new() };
    let paies = paies_a_valider(ctx, compagnie, &o, mois, &gardees, &siens)?;
    let saisie = saisie_de(&o);
    // Une validation qui ne change rien garde sa version et la date de celle-ci : la version est la meme.
    let (version, le) = match precedente.as_ref().and_then(|p| Some((p, p.version?))) {
        Some((p, n)) if p.saisie.as_ref() != Some(&saisie) || !memes_chiffres(&gardees, &paies) => (nouvelle_version(racine, &mut o, p, n, &siens, le)?, le),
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
    // Le premier mois que la validation a refait (ou ecrit) : ce qui le suit reprend son report.
    let premier_refait = paies.iter().find(|(m, p)| anciennes.get(*m) != Some(*p)).map(|(m, _)| *m);
    for (m, p) in paies {
        crate::paies::poser(racine, &o, m, Some(p))?;
    }
    let e = o.brut_mut();
    e.precedente = None;
    e.valide = Some(stock::Validation { le, version: Some(version), saisie: Some(saisie) });
    stock::ecrire_a_sa_place(ctx, &mut o)?;
    if let Some(premier) = premier_refait {
        reporter(ctx, compagnie, &o, premier, departs)?;
    }
    Valide::de(o).ok_or_else(|| refus("validation illisible"))
}

/// Les paies que la validation de `o` ecrit, une par mois qu'il couvre jusqu'au present (`mois_present`). `anciennes` : celles de la
/// validation qu'elle remplace ; `siens` : ce qui est parti de l'engagement.
fn paies_a_valider(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, mois: Mois, anciennes: &BTreeMap<Mois, PaieEcrite>, siens: &[Depart]) -> R<BTreeMap<Mois, PaieEcrite>> {
    let mut paies = BTreeMap::new();
    let en_cours = EnValidation::ouvrir(o);
    let present = mois_present(ctx);
    // Un contrat sans terme court jusqu'au present au moins.
    for m in o.mois_couverts(present.max(mois))?.into_iter().filter(|m| *m <= present) {
        let partis = documents_partis(siens, m).is_some();
        let garde = match anciennes.get(&m) {
            Some(f) if partis => {
                let salarie = o.carte().salarie.clone();
                let saisie = saisie_comptee_valide(ctx, o, m, salarie.as_ref())?.map(ValeurLue::Saisie);
                let ecrite = f.empreinte.entrees.get(&stock::cle_de_saisie(m, salarie.as_ref())).cloned();
                (saisie.is_some() && saisie == ecrite && imprevus_tiennent(ctx, compagnie, f)?).then_some(f)
            }
            _ => None,
        };
        let p = match garde {
            Some(f) => f.clone(),
            None => {
                let mut p = calculer(ctx, compagnie, o, m)?;
                match anciennes.get(&m).filter(|_| partis) {
                    // Une paie partie, refaite aux memes chiffres : le bulletin parti reste juste, elle garde ses numeros.
                    Some(f) if chiffres_egaux(f, &p) => garder_les_numeros(f, &mut p),
                    // Une paie partie, refaite : son bulletin sera un rectificatif de celui qui est parti.
                    Some(f) => {
                        if let Some(parti) = f.bulletin.clone().or_else(|| f.rectifie.clone()) {
                            p.rectifie = Some(parti);
                        }
                    }
                    None => {}
                }
                p
            }
        };
        en_cours.calculee(m, &p);
        paies.insert(m, p);
    }
    Ok(paies)
}

/// Une paie refaite aux memes chiffres que la paie partie `f` garde ses numeros : son bulletin, son premier N CE, le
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

/// Les imprevus que la paie ecrite `f` a lus (le magasin, `imprevus::DOSSIER`) valent-ils encore ce qu'ils valaient ?
/// Un arret saisi ou corrige apres le depart du mois les change : la paie partie se refait alors a la revalidation, et
/// l'ecart passe en regularisation (`apres_un_imprevu`).
fn imprevus_tiennent(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, f: &PaieEcrite) -> R<bool> {
    let entrees: BTreeMap<CleLue, ValeurLue> = f.empreinte.entrees.iter().filter(|(k, _)| du_magasin_des_imprevus(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    empreinte::tient(ctx, compagnie, &entrees, &mut empreinte::Relues::default())
}

/// Une lecture du magasin des imprevus : les imprevus d'un salarie, ou un chemin du magasin.
fn du_magasin_des_imprevus(k: &CleLue) -> bool {
    matches!(k, CleLue::Imprevus { .. }) || k.chemin().is_some_and(|c| c.dans_la_compagnie(&crate::imprevus::DOSSIER))
}

/// Ce que la revalidation d'un engagement, apres un imprevu change (`apres_un_imprevu`), a donne.
pub enum Revalidation {
    /// Une paie a change : l'ecart d'une paie partie se regularise
    /// (`a_refaire` : le bulletin rectificatif, la DSN qui le porte).
    Changee(Valide),
    /// La paie partie ne se calcule pas encore (une indemnite a dire...) : qui, et le refus du calcul. Rien n'est ecrit
    /// pour lui ; la revalidation se refait au geste suivant sur l'imprevu.
    Attend(String, Echec),
}

/// UN IMPREVU CHANGE APRES LE DEPART DU MOIS (un arret saisi, ses indemnites corrigees, une absence) : chaque engagement
/// valide de `salarie` dont des documents sont partis se revalide (`valider`), comme une modification, dans son
/// brouillon. Une paie partie dont les imprevus ont change se refait (`imprevus_tiennent`) : si un chiffre change,
/// l'engagement prend une version nouvelle, la version d'avant garde ce qui est parti, et l'ecart suit le chemin de
/// toute correction d'un mois parti (un bulletin rectificatif verse avec une paie suivante ; la DSN du mois tant que
/// l'annule-et-remplace est admis, sinon la DSN qui porte la correction). Le mois parti ne se redepose pas. Un contrat
/// repris d'un ancien logiciel qui continue ici se revalide comme les autres : ses mois repris ne sont pas les siens
/// (`Objet::importe_seul`), seuls ses mois payes ici se refont. Rend les engagements dont une paie a change, et ceux qui
/// attendent.
pub fn apres_un_imprevu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, departs: &Departs) -> R<Vec<Revalidation>> {
    let mut out = Vec::new();
    for o in crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets() {
        if !o.est_valide() || o.est_non_actif() || o.importe_seul() || o.carte().salarie.as_ref() != Some(salarie) {
            continue;
        }
        if !ses_departs(&o, departs).iter().any(|d| d.envoi == Envoi::Documents) {
            continue;
        }
        let mois = o.premier_mois();
        let rang = rang_dans(ctx, &o, mois)?;
        let avant = crate::paies::presentes(&ctx.racine, &o)?;
        let brouillon = stock::Brouillon::ouvrir(&ctx.racine);
        match valider(ctx, compagnie, mois, rang, departs) {
            Ok(v) => {
                brouillon.ecrire()?;
                if !memes_chiffres(&avant, &crate::paies::presentes(&ctx.racine, v.objet())?) {
                    out.push(Revalidation::Changee(v));
                }
            }
            Err(m) => out.push(Revalidation::Attend(qui_de(ctx, &o), m)),
        }
    }
    Ok(out)
}

/// L'empreinte de la saisie de `mois` dont la paie de l'engagement `o` (de `salarie`) depend, `o` compte comme valide,
/// comme son calcul le compte (`calculer_les_rangs`) : celle qu'une paie ecrite de `o` porte si ce que le mois dit d'elle
/// n'a pas change.
fn saisie_comptee_valide(ctx: &Contexte, o: &Objet, mois: Mois, salarie: Option<&IdSalarie>) -> R<Option<socle::fichiers::EmpreinteDeSaisie>> {
    let Some(mut data) = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(mois)? else { return Ok(None) };
    let i = rang_dans(ctx, o, mois)?;
    let Some(e) = i.dans_mut(&mut data.engagements) else { return Ok(None) };
    if e.valide.is_none() {
        e.valide = Some(crate::saisie::Validee::default());
    }
    Ok(Some(stock::empreinte_de_saisie(&data, salarie)))
}

/// L'engagement de rang `rang` de l'ecran de `mois`, rouvert (`modifier`), est-il a revalider ? Sa saisie dit autre
/// chose que sa validation mise de cote, ou celle-ci ne dit pas tout ce qu'un envoi emporte (`a_revalider`). Faux pour un
/// engagement qui n'a pas ete rouvert.
pub fn a_revalider_rouvert(ctx: &Contexte, mois: Mois, rang: RangDansLeMois) -> R<bool> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objet_du_mois(mois, rang)?.is_some_and(|o| {
        o.brut.precedente.as_ref().is_some_and(|p| p.saisie.as_ref() != Some(&saisie_de(&o)) || a_revalider(ctx, &o, stock::Version::Presente(p)).is_some())
    }))
}

/// LE MOIS OU LE CONTRAT CHANGE entre la version `passee` d'un engagement valide (sa saisie gardee) et son present : le
/// premier mois dont les clauses (`CLAUSES`) different. C'est de ce mois que l'avenant prend effet (R1221-40 : « au plus
/// tard a la date de prise d'effet de cette modification », `atelier/reference/sources/code-du-travail/
/// articles-20261029.md`, l. 856). `None` : aucun mois ne change. `regles` : celles des rubriques de la compagnie
/// (`droit::contexte::LuDeLaCompagnie::regles`).
pub fn mois_du_changement(lu: &droit::contexte::LuDeLaCompagnie, v: &Valide, passee: stock::Version) -> R<Option<Mois>> {
    let Some(saisie) = passee.saisie() else { return Ok(None) };
    let regles = lu.regles();
    let ancien = v.objet.d_apres_la_saisie(saisie);
    let mensuel = v.objet.mensuel()?;
    // Les mois ou l'une des versions a une paie (`paies::mois_ecrits`), et ceux que l'une des saisies a touches.
    let mut mois: Vec<Mois> = crate::paies::mois_ecrits(&lu.racine, &v.objet)?.into_iter().chain(v.objet.mois_saisis()).chain(ancien.mois_saisis()).collect();
    mois.sort();
    mois.dedup();
    // Ce que le contrat voit de chaque mois (`carte_du_contrat`), ses clauses.
    let garder = |x: Option<Carte>| -> R<Option<Carte>> { x.map(|c| carte_du_contrat(&regles, &c).map(|c| clauses_de(&c, mensuel))).transpose() };
    for m in mois {
        if garder(v.objet.vue(m, &lu.catalogues)?)? != garder(ancien.vue(m, &lu.catalogues)?)? {
            return Ok(Some(m));
        }
    }
    Ok(None)
}

/// « MODIFIER… » : l'engagement repasse en saisie. Sa validation se garde (`precedente`) pour la suivante.
pub fn modifier(ctx: &Contexte, mois: Mois, rang: RangDansLeMois) -> R<EnSaisie> {
    let mut o = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objet_du_mois(mois, rang)?.ok_or_else(|| socle::refus!("{} : pas d'engagement de rang {}", mois, rang))?;
    if let Some(v) = o.brut_mut().valide.take() {
        o.brut_mut().precedente = Some(v);
        stock::ecrire_a_sa_place(ctx, &mut o)?;
    }
    Ok(EnSaisie { objet: o })
}

// ------------------------------------------------------------------ supprimer, ou ne plus etre actif

/// CE QUI EST PARTI de l'engagement `o`, dit en mots (« la DPAE, le 02/03/2026 ») : ce que la couche des envois dit
/// (`departs`), et une version gardee parce qu'un envoi l'avait emportee. Vide : rien n'est parti, il se supprime.
pub fn ce_qui_est_parti(o: &Objet, departs: &Departs) -> Vec<String> {
    let mut out: Vec<String> = ses_departs(o, departs)
        .iter()
        .map(|d| format!("{}, le {}", crate::versions::quoi_du_depart(d), d.le.jour().jj_mm_aaaa()))
        .collect();
    out.dedup();
    if out.is_empty() && !o.brut.versions.is_empty() {
        out.push("une version qu'un envoi a emportee".to_string());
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
            "{} : déjà parti : {}. Il ne se supprime plus ; il peut devenir non actif : il reste dans la compagnie, avec ses versions, et ne compte plus dans aucune paie ni aucune déclaration. Rien n'est effacé.",
            qui_de(ctx, o),
            partis.join(" ; "),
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

    /// LA CORRECTION de `mois` que la DSN de `porteur` doit porter pour lui : ce qui a ete declare pour ce mois par les
    /// DSN anterieures a `porteur` (`paies_declarees`), quand la derniere ne l'a pas declare non actif ; `None` sinon.
    pub fn correction_due(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, departs: &Departs, mois: Mois, porteur: Mois) -> R<Option<Vec<Declaree>>> {
        let declarees = paies_declarees(ctx, compagnie, &self.objet, departs, mois, Some(porteur))?;
        let due = declarees.last().is_some_and(|d| d.version != self.version);
        Ok(due.then_some(declarees))
    }
}

/// « NE PLUS ETRE ACTIF » : l'engagement de rang `rang` dans l'ecran de `mois`, dont quelque chose est parti, garde sa
/// validation parmi ses versions (datee du `le` de la desactivation) et devient non actif. Refus quand rien n'est parti :
/// il se supprime (`supprimer`) ; rien n'est ecrit.
pub fn desactiver(ctx: &Contexte, mois: Mois, rang: RangDansLeMois, departs: &Departs) -> R<NonActif> {
    let racine = &ctx.racine;
    let mut o = stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objet_du_mois(mois, rang)?.ok_or_else(|| socle::refus!("{} : pas d'engagement de rang {}", mois, rang))?;
    if ce_qui_est_parti(&o, departs).is_empty() {
        return Err(socle::refus!("{} : rien n'est parti de cet engagement ; il se supprime, il ne devient pas non actif. Rien n'est écrit.", qui_de(ctx, &o)));
    }
    let le = maintenant();
    // La validation presente : la derniere version, gardee telle quelle.
    let derniere = o.brut_mut().valide.take();
    // Sa version suit la derniere validee : son present, rien de paye, est une version de plus.
    let version = match o.brut.versions.iter().map(|v| v.version).chain(derniere.as_ref().and_then(|v| v.version)).max() {
        Some(v) => v.suivante(),
        None => VersionDeLEngagement::premiere(),
    };
    if let Some((v, n)) = derniere.and_then(|v| Some((v.clone(), v.version?))) {
        crate::paies::garder_la_version(racine, &o, n)?;
        o.brut_mut().versions.push(stock::VersionPassee { version: n, valide_le: v.le, remplacee_le: le.clone(), saisie: v.saisie });
    }
    // Rien de paye : il n'a plus de paie presente.
    for m in crate::paies::mois_ecrits(racine, &o)? {
        crate::paies::poser(racine, &o, m, None)?;
    }
    o.brut_mut().non_actif = Some(stock::NonActif { le, version });
    stock::ecrire_a_sa_place(ctx, &mut o)?;
    NonActif::de(o).ok_or_else(|| refus("desactivation illisible"))
}

/// Les engagements non actifs que `mois` montrerait, tels qu'ils sont ecrits.
pub fn non_actifs_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<NonActif>> {
    Ok(stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.non_actifs_du_mois(mois)?.into_iter().filter_map(NonActif::de).collect())
}

/// LE RECALCUL DE LUI-MEME, a la lecture de `mois` (`du_mois`) : chaque engagement valide du mois dont la paie de ce mois
/// n'est plus juste (son empreinte ne tient plus, ou elle manque : un contrat sans terme qui entre dans un nouveau mois)
/// se recalcule et se reecrit. Un chiffre qui change note pourquoi, et quand ; rien d'autre ne change. Si un envoi a
/// emporte la paie de ce mois (sa DSN, ses documents, le contrat parti sur sa version), le chiffre qui change fait une
/// version datee (`nouvelle_version`) : la version d'avant garde ce qui est parti.
///
/// UNE DECISION DE L'EDITEUR NE REFAIT RIEN D'ELLE-MEME (Leandre, 02/12/2026 : « ça doit être une action de la
/// personne ») : une paie dont seule une decision de l'editeur (le code qui calcule, une regle datee :
/// `empreinte::code_ou_regle_change`) change les chiffres se lit telle qu'elle est ecrite et attend son recalcul
/// (`RecalculAttendu`, en `Passe::Lecture`) ; le geste de la personne la refait (`Passe::Recalcul`). Une decision qui
/// ne change aucun chiffre renouvelle l'empreinte sans rien dire. Ce que la compagnie change elle-meme (sa saisie, une
/// fiche, un arret, le taux de PAS recu) se recalcule a la lecture, avec ce que l'editeur a change.
///
/// Un mois dont les documents sont partis ne bouge que par une decision de l'editeur, et la paie refaite rectifie le
/// bulletin parti. Un taux de PAS recu, une configuration, une autre saisie ne touchent pas un mois parti : un premier
/// taux personnalise recu apres la grille « ne s'applique que pour l'avenir », sans regularisation (BOI-IR-PAS-30-10-50,
/// § 20, `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-20190227.html`). Un mois fini (`fini`) ne regarde que la
/// decision de l'editeur ; un mois d'apres le present n'a pas de paie (`mois_present`).
fn rafraichir(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &Departs, passe: Passe) -> R<Rafraichi> {
    // Au contexte du mois, quel que soit le jour de celui qui lit : ce que l'empreinte relit (les fiches) vaut au mois paye.
    let present = mois_present(ctx);
    let ctx = &ctx.du_mois(mois)?;
    // Ce qui ne tient plus : le rang dans l'ecran, l'engagement, sa paie ecrite du mois, si ses documents sont partis, et
    // si seule une decision de l'editeur la change.
    let mut a_refaire: Vec<ARecalculer> = Vec::new();
    let mut relues = empreinte::Relues::default();
    let mut reecrit = false;
    let mut attendues: Vec<(RangDansLeMois, Attente)> = Vec::new();
    // CE DONT UNE PAIE DEPEND SE LIT TEL QU'IL EST ECRIT : la paie d'un mois d'avant qu'elle a lue (`paies <mois>
    // <salarie>`) se compare a son empreinte sans se recalculer d'abord. Qu'elle se reecrive, et l'empreinte de celle-ci
    // ne tient plus : elle se refait a sa prochaine lecture.
    let etats = tels_qu_ecrits(ctx, mois, departs)?;
    for (i, e) in RangDansLeMois::de_chacun(&etats) {
        let (v, parti) = match e {
            Etat::Valide(v) => (v, false),
            Etat::Partis(p) => (p.valide(), true),
            Etat::EnSaisie(_) => continue,
        };
        let ancienne = v.paie_ecrite(&ctx.racine, mois)?;
        // Une paie qui manque (un contrat sans terme qui entre dans le mois) s'ecrit.
        let parti = parti && ancienne.is_some();
        // UN MOIS FINI ne regarde que la decision de l'editeur : rien d'autre ne le relit.
        let fini = ancienne.is_some() && fini(ses_departs(&v.objet, departs), mois);
        // AUCUNE PAIE POUR UN MOIS QUI N'EST PAS ENCORE LA : elle s'ecrira quand il sera le present, avec ses regles.
        if ancienne.is_none() && mois > present {
            continue;
        }
        let empreinte_ecrite = ancienne.as_ref().map(|a| &a.empreinte);
        let change = empreinte_ecrite.filter(|_| parti).map(|e| empreinte::code_ou_regle_change(ctx, compagnie, e, mois, &mut relues)).transpose()?.is_some_and(|c| c);
        // Partie, elle ne bouge que par une decision de l'editeur : on la cherche d'abord (quelques entrees), et
        // l'empreinte entiere ne se verifie que si elle a lieu.
        if parti && !change {
            if fini {
                continue;
            }
            // Partie, elle ne bouge pas ; le compteur avant le mois, que le mois suivant reprend, suit les mois d'avant.
            if let Some(a) = ancienne.as_ref().filter(|a| a.conges_avant.is_some()) {
                if let Some(nouvelle) = conges_avant_a_jour(ctx, compagnie, &v.objet, a, mois, &mut relues)? {
                    crate::paies::poser(&ctx.racine, &v.objet, mois, Some(nouvelle))?;
                    reecrit = true;
                }
            }
            continue;
        }
        let tient = empreinte_ecrite.map(|en| empreinte::tient(ctx, compagnie, &en.entrees, &mut relues)).transpose()?.is_some_and(|t| t);
        if tient {
            continue;
        }
        // Partie, seule la decision de l'editeur l'a amenee ici ; sinon, ce qui n'est pas du code tient-il encore ?
        let editeur_seul = match empreinte_ecrite {
            Some(_) if parti => true,
            Some(en) => {
                let hors_du_code: BTreeMap<CleLue, ValeurLue> = en.entrees.iter().filter(|(k, _)| !empreinte::est_du_code(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
                empreinte::tient(ctx, compagnie, &hors_du_code, &mut relues)?
            }
            None => false,
        };
        a_refaire.push(ARecalculer { rang: i, objet: v.objet.clone(), ancienne: ancienne.as_deref().cloned(), parti, editeur_seul });
    }
    if a_refaire.is_empty() {
        return Ok(Rafraichi { etats: (!reecrit).then_some(etats), refus: Vec::new(), attendues });
    }
    // UN CALCUL PAR SALARIE (`calculer_les_rangs`) : le refus de l'un est le sien, les paies des autres s'ecrivent.
    let mut salaries: Vec<IdSalarie> = Vec::new();
    for x in &a_refaire {
        let s = x.objet.carte().salarie.clone().ok_or_else(|| socle::fichiers::absent("salarie"))?;
        if !salaries.contains(&s) {
            salaries.push(s);
        }
    }
    let mut refus: Vec<(RangDansLeMois, Echec)> = Vec::new();
    let mut calculees: Vec<(ARecalculer, PaieEcrite)> = Vec::new();
    for s in &salaries {
        let siens: Vec<ARecalculer> = a_refaire.iter().filter(|x| x.objet.carte().salarie.as_ref() == Some(s)).cloned().collect();
        let rangs: Vec<RangDansLeMois> = siens.iter().map(|x| x.rang).collect();
        match calculer_les_rangs(ctx, compagnie, mois, &rangs) {
            Ok(nouvelles) => calculees.extend(siens.into_iter().zip(nouvelles)),
            Err(m) => {
                // UN RECALCUL ATTENDU QUI REFUSE ne s'avale pas : la paie attend, avec son refus, au geste comme a la
                // lecture.
                for x in siens.iter().filter(|x| x.editeur_seul || x.parti) {
                    if let Some(a) = &x.ancienne {
                        let pourquoi = RecalculAttendu::de_l_empreinte(ctx, &a.empreinte, mois)?;
                        attendues.push((x.rang, Attente { qui: qui_de(ctx, &x.objet), salarie: x.objet.carte().salarie.clone(), pourquoi, change: CeQueChangeLeRecalcul::Refuse(m.clone()) }));
                    }
                }
                refus.extend(rangs.into_iter().map(|i| (i, m.clone())));
            }
        }
    }
    for (ARecalculer { rang, objet: mut o, ancienne, parti, editeur_seul }, mut nouvelle) in calculees {
        // SEULE UNE DECISION DE L'EDITEUR CHANGE SES CHIFFRES : ce qui a change dans l'empreinte dit pourquoi
        // (`RecalculAttendu::de_l_empreinte`) ; a la lecture, elle attend la personne ; au geste, elle se refait et ecrit
        // la meme raison.
        let attendu = match &ancienne {
            Some(a) if (editeur_seul || parti) && !chiffres_egaux(a, &nouvelle) => Some(RecalculAttendu::de_l_empreinte(ctx, &a.empreinte, mois)?),
            _ => None,
        };
        let raison = match (&ancienne, attendu) {
            (_, Some(at)) => Some(at.raison()),
            (Some(a), None) if !chiffres_egaux(a, &nouvelle) => Some(raison(a, &nouvelle)?),
            (Some(a), None) => {
                if a.recalcul.is_some() {
                    nouvelle.recalcul = a.recalcul.clone();
                }
                None
            }
            (None, None) => None,
        };
        if let (Some(pourquoi), Some(a)) = (attendu, &ancienne) {
            let change = if chiffres_egaux(&a.ce_que_la_dsn_lit(), &nouvelle.ce_que_la_dsn_lit()) { CeQueChangeLeRecalcul::LeBulletinSeul } else { CeQueChangeLeRecalcul::LaDsn };
            attendues.push((rang, Attente { qui: qui_de(ctx, &o), salarie: o.carte().salarie.clone(), pourquoi, change }));
            if passe == Passe::Lecture {
                continue;
            }
        }
        let le = maintenant();
        if let Some(r) = &raison {
            nouvelle.recalcul = Some(Recalcul { le: le.clone(), raison: r.to_string() });
        }
        match (&raison, parti, &ancienne) {
            // Partie, sans chiffre qui change : l'empreinte se renouvelle, la paie garde ses numeros.
            (None, true, Some(a)) => garder_les_numeros(a, &mut nouvelle),
            // Partie, elle ne change que par une decision de l'editeur : un bulletin rectificatif.
            (Some(_), true, a) => {
                if let Some(b) = a.as_ref().and_then(|a| a.bulletin.clone().or_else(|| a.rectifie.clone())) {
                    nouvelle.rectifie = Some(b);
                }
            }
            (_, _, a) => {
                if let Some(r) = a.as_ref().and_then(|a| a.rectifie.clone()) {
                    nouvelle.rectifie = Some(r);
                }
            }
        }
        // Un chiffre, ou ce que la paie a lu (la fiche, la saisie du mois), qui change sur une paie qu'un envoi a emportee
        // (la DSN du mois, ses documents) : la version sur laquelle il est parti se garde, datee, avec ce qu'il a emporte.
        // Un contrat (ou un avenant) parti emporte les paies ecrites de sa version : c'est d'elles que l'avenant suivant
        // relit ce que la salariee a recu a signer (`paie_ecrite_relue`) ; une paie de cette version qui se refait
        // (une regle nouvelle, une fiche changee) ne les reecrit pas.
        if raison.is_some() || !ancienne.as_ref().is_some_and(|a| meme_lu(a, &nouvelle)) {
            let emportee: Vec<Depart> = ses_departs(&o, departs)
                .iter()
                .filter(|d| match d.envoi {
                    Envoi::Documents | Envoi::Dsn => d.mois == Some(mois),
                    Envoi::Contrat => ancienne.is_some(),
                    Envoi::Dpae | Envoi::Signalement => false,
                })
                .cloned()
                .collect();
            // Une validation a revalider (`a_revalider`) n'a rien emporte : sa paie se refait, sans version.
            let actuelle = o.brut.valide.clone().filter(|v| a_revalider(ctx, &o, stock::Version::Presente(v)).is_none());
            if let Some((actuelle, n)) = actuelle.as_ref().and_then(|a| Some((a, a.version?))) {
                let suivante = nouvelle_version(&ctx.racine, &mut o, actuelle, n, &emportee, le)?;
                if suivante != n {
                    if let Some(v) = o.brut_mut().valide.as_mut() {
                        v.version = Some(suivante);
                    }
                    stock::ecrire_a_sa_place(ctx, &mut o)?;
                }
            }
        }
        crate::paies::poser(&ctx.racine, &o, mois, Some(nouvelle))?;
        reecrit = true;
    }
    Ok(Rafraichi { etats: (!reecrit && refus.is_empty()).then_some(etats), refus, attendues })
}

/// Une paie a recalculer (`rafraichir`) : son rang dans l'ecran, son engagement, sa paie ecrite du mois, si ses documents
/// sont partis, et si seule une decision de l'editeur (le code qui calcule, une regle datee) a pu la changer.
#[derive(Clone)]
struct ARecalculer {
    rang: RangDansLeMois,
    objet: Objet,
    ancienne: Option<PaieEcrite>,
    parti: bool,
    editeur_seul: bool,
}

/// LE REPORT SUIT CE QUI LE PRECEDE, A L'ECRITURE : la validation de l'engagement `o` a refait sa paie de `premier` ;
/// chaque paie partie de son salarie dans les mois d'apres, jusqu'au present, du plus ancien au plus recent, remet a jour
/// l'etat qu'elle tient pour le mois suivant (`conges_avant_a_jour`) : un mois fini ne se relit pas, et le premier mois
/// en cours reprend un etat juste. Une paie qui n'est pas partie se refait a sa lecture (son empreinte ne tient plus).
fn reporter(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, premier: Mois, departs: &Departs) -> R<()> {
    let Some(cle) = &o.carte().salarie else { return Ok(()) };
    let present = mois_present(ctx);
    for mois in crate::paies::mois_payes(&ctx.racine)?.into_iter().filter(|m| *m > premier && *m <= present) {
        let ctx = &ctx.du_mois(mois)?;
        let mut relues = empreinte::Relues::default();
        for e in tels_qu_ecrits(ctx, mois, departs)? {
            let Etat::Partis(p) = e else { continue };
            let v = p.valide();
            if v.objet.carte().salarie.as_ref() != Some(cle) {
                continue;
            }
            if let Some(a) = v.paie_ecrite(&ctx.racine, mois)?.filter(|a| a.conges_avant.is_some()) {
                if let Some(nouvelle) = conges_avant_a_jour(ctx, compagnie, &v.objet, &a, mois, &mut relues)? {
                    crate::paies::poser(&ctx.racine, &v.objet, mois, Some(nouvelle))?;
                }
            }
        }
    }
    Ok(())
}

/// LE COMPTEUR AVANT LE MOIS D'UNE PAIE PARTIE, a jour des mois d'avant : la paie partie ne bouge pas, mais l'etat
/// qu'elle tient pour le mois suivant (`CONGES_AVANT`) suit ce dont il depend (les paies validees des mois qu'il lit,
/// les fiches). `None` : il tient. Sinon, la paie ecrite avec l'etat refait, et ce qu'il a lu dans son empreinte.
fn conges_avant_a_jour(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, ancienne: &PaieEcrite, mois: Mois, relues: &mut empreinte::Relues) -> R<Option<PaieEcrite>> {
    let entrees = &ancienne.empreinte.entrees;
    let de_lui = |k: &CleLue| matches!(k, CleLue::Datee(LectureDatee::Paies { .. }) | CleLue::Fiches { .. });
    let siennes: BTreeMap<CleLue, ValeurLue> = entrees.iter().filter(|(k, _)| de_lui(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    if empreinte::tient(ctx, compagnie, &siennes, relues)? {
        return Ok(None);
    }
    let cle = o.carte().salarie.clone().ok_or_else(|| socle::fichiers::absent("salarie"))?;
    let fin = mois.dernier_jour();
    // Un compteur avant le mois n'est tenu que pour un engagement paye au mois (`conges::compteur_ecrit`).
    let Some(au) = o.au_mois_depuis()?.and_then(|(_, nature)| nature.au_mois()) else { return Ok(None) };
    let (avant, mut lues) = empreinte::suivre(ctx, || crate::conges::avant_le_mois(ctx, compagnie, &au, &cle, &fin, mois))?;
    lues.extend([empreinte::fiches(ctx, mois, &cle, o.carte().spectacle.as_ref())?]);
    let mut nouvelle = ancienne.clone();
    nouvelle.conges_avant = Some(avant);
    nouvelle.empreinte.entrees.retain(|k, _| !de_lui(k));
    nouvelle.empreinte.entrees.extend(lues.into_iter().filter(|(k, _)| de_lui(k)));
    Ok(Some(nouvelle))
}

// ------------------------------------------------------------------ ce qui est a refaire

/// Ce que dit le contrat, dans la saisie d'un engagement : ses parties, son objet, ses dates, sa remuneration, sa nature
/// et son emploi. INFERENCE : la liste suit les marqueurs du modele de contrat (`donnees/modeles/`) ; les lignes d'un
/// contrat paye au mois se composent chaque mois et ne sont pas des clauses.
pub(crate) const CLAUSES: [Champ; 16] = [
    Champ::Salarie, Champ::Spectacle, Champ::Debut, Champ::Fin, Champ::Numero, Champ::Lignes, Champ::Lieu, Champ::Nature,
    Champ::MotifRecours, Champ::QuotiteContrat, Champ::QuotiteReference, Champ::ModaliteTempsTravail, Champ::SalaireMensuel,
    Champ::Emploi, Champ::Metier, Champ::Statut,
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

/// LA SAISIE TELLE QUE LE CONTRAT LA VOIT (`carte_du_contrat`) : sa carte et les faits de chaque mois ; ses avenants ne
/// datent que des termes (`saisie::Groupe::Terme`), jamais des lignes, un fait.
fn saisie_du_contrat(regles: &R<droit::catalogue::Regles>, s: &stock::Saisie) -> R<stock::Saisie> {
    let mut faits = BTreeMap::new();
    for (m, f) in &s.faits {
        faits.insert(*m, carte_du_contrat(regles, f)?);
    }
    Ok(stock::Saisie { carte: carte_du_contrat(regles, &s.carte)?, avenants: s.avenants.clone(), faits, metiers_crees: s.metiers_crees.clone() })
}

/// Les clauses d'une carte (`CLAUSES`), sans les lignes d'un contrat paye au mois.
fn clauses_de(c: &Carte, mensuel: bool) -> Carte {
    let mut out = Carte::default();
    for k in CLAUSES.into_iter().filter(|k| !(mensuel && *k == Champ::Lignes)) {
        out.prendre(c, k);
    }
    out
}

/// Les clauses d'une saisie gardee (`saisie_de`) : celles de son premier mois, chaque changement d'une clause, et
/// celles que les faits de chaque mois d'apres disent. Une version sans saisie n'en dit aucune.
fn clauses(saisie: Option<&stock::Saisie>, mensuel: bool) -> Option<stock::Saisie> {
    saisie.map(|s| clauses_de_la_saisie(s, mensuel))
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
        faits: s.faits.iter().map(|(m, f)| (*m, clauses_de(f, mensuel))).collect(),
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
                if avant != maintenant {
                    out.push(ARefaire::Dpae { depuis: d.version, debut_declare: avant });
                }
            }
            // Un signalement (arret, reprise, fin de contrat) part sur sa version ; il ne porte pas de paie.
            Envoi::Signalement => {}
            Envoi::Documents | Envoi::Dsn => {
                let Some(m) = d.mois else { continue };
                let presente = match actuelle {
                    Some(a) => paie(stock::Version::Presente(a), m)?,
                    None => None,
                };
                // Le bulletin lit toute la paie ; la DSN, ce qu'elle en declare (`PaieEcrite::ce_que_la_dsn_lit`).
                let egaux = |a: &PaieEcrite, b: &PaieEcrite| match d.envoi {
                    Envoi::Dsn => chiffres_egaux(&a.ce_que_la_dsn_lit(), &b.ce_que_la_dsn_lit()),
                    _ => chiffres_egaux(a, b),
                };
                // Un bulletin se refait sur une paie du mois : sans paie du mois au present (le contrat a quitte ce
                // mois apres l'envoi de ses documents), aucun bulletin ne se fabrique, et aucun ne s'annonce.
                let change = match (paie(passee, m)?, presente) {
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
/// logiciel) : rien a faire si l'engagement dit ce que dit le papier signe (l'avenant qui attendait n'attend plus) ;
/// sinon l'avenant qui attend vaut s'il est a jour, ou se refait. Un contrat signe hors du logiciel n'a d'avenant que
/// pour un terme date apres son premier mois (`stock::DATES`). Ne se compare pas, et se dit sur ce contrat seul
/// (`AFaire::Inconnu`) : un papier signe dont la version ne se retrouve pas, un avenant parti sans numero. Tous les
/// lecteurs (la boite, l'etape Contrat, la pastille, l'horloge, l'avenant, les gestes qui envoient) lisent ceci.
pub fn etat_des_papiers(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs) -> R<EtatDesPapiers> {
    let papiers = ses_papiers(&v.objet, departs);
    let signe = papiers.iter().rfind(|p| p.signe.is_some());
    let dernier = papiers.last();
    let attente = papier_qui_peut_attendre(papiers);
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
        let actuelle = v.objet.brut.valide.as_ref().and_then(|a| a.saisie.as_ref());
        let regles = ctx.lu.regles();
        let presente = actuelle.map(|s| saisie_du_contrat(&regles, s)).transpose()?;
        let mensuel = v.objet.mensuel()?;
        let change = |depuis: Option<VersionDeLEngagement>| change_depuis(ctx, compagnie, &regles, v, depuis, presente.as_ref(), mensuel);
        // Le papier qui attend est-il a jour ? Parti sur une version qui ne se retrouve pas, il ne l'est pas : il se refait.
        let a_jour = |p: &Papier| -> R<bool> {
            match version_dite(v, p) {
                Ok(n) => Ok(!change(Some(n))?),
                Err(_) => Ok(false),
            }
        };
        let Some(s) = signe else {
            if signe_ailleurs(ctx, &v.objet)? {
                // SIGNE HORS DU LOGICIEL : ce qu'il dit est ce que dit le premier mois ; l'avenant qui attend vaut s'il
                // est a jour, sinon il se refait.
                if !change(None)? {
                    return Ok((AFaire::Rien, None));
                }
                return Ok(match attente {
                    Some(a) if a_jour(a)? => (AFaire::Rien, Some(a)),
                    _ => (AFaire::Avenant { depuis: None, accord: None }, attente),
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
        let du_signe = version_dite(v, s).map_err(|e| refus(format!("{} L'avenant qui dit ce qui a changé depuis s'écrit hors du logiciel.", e.phrase)))?;
        if !change(Some(du_signe))? {
            return Ok((AFaire::Rien, None));
        }
        // Un avenant au papier signe : celui qui attend vaut s'il est a jour, sinon il se refait sous son numero.
        if let Some(a) = attente {
            if a_jour(a)? {
                return Ok((AFaire::Rien, Some(a)));
            }
        }
        Ok((AFaire::Avenant { depuis: Some(du_signe), accord: accord_des_parties(v, du_signe) }, attente))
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
/// renvoye apres une signature n'attend jamais : on ne compare qu'au papier signe). La decision dit s'il attend vraiment
/// (`etat_des_papiers`) ; un contrat sans lui n'a rien a relever.
pub fn papier_qui_peut_attendre(papiers: &[Papier]) -> Option<&Papier> {
    let un_signe = papiers.iter().any(|p| p.signe.is_some());
    papiers.last().filter(|p| p.signe.is_none() && (p.avenant.is_some() || !un_signe))
}

/// L'ACCORD DES PARTIES sur ce qu'un avenant fait signer (3090, art. 7.1 ; 1285, V.3 : « avenant écrit au plus tard 15
/// jours ouvrés après l'accord verbal des parties ») : la premiere validation qui a change ce que disait le papier signe
/// sur la version `du_signe`, quand l'engagement l'a remplacee (`stock::VersionPassee::remplacee_le`). INFERENCE : la
/// validation date l'accord. `None` : la version signee est la presente (rien n'a change).
fn accord_des_parties(v: &Valide, du_signe: VersionDeLEngagement) -> Option<Moment> {
    v.versions().iter().find(|x| x.version == du_signe).map(|x| x.remplacee_le)
}

/// La version sur laquelle le papier `p` du contrat de `v` est parti. Une ancienne ligne du journal qui ne la dit pas :
/// la version en vigueur quand il est parti, que l'engagement garde (validee avant son depart, remplacee apres) ; ni
/// l'une ni l'autre (l'engagement a ete valide de nouveau depuis, sans garder ce qu'il disait) : ce qu'il a dit ne se
/// compare pas, et le refus nomme le contrat.
pub fn version_dite(v: &Valide, p: &Papier) -> R<VersionDeLEngagement> {
    if let Some(n) = p.version {
        return Ok(n);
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
    if let Some(n) = v.objet.brut.valide.as_ref().filter(|a| avant(a.le)).and_then(|a| a.version) {
        return Ok(n);
    }
    if let Some(x) = v.versions().iter().find(|x| avant(x.valide_le) && apres(x.remplacee_le)) {
        return Ok(x.version);
    }
    let numero = crate::numeros::numero_dit(v.objet.brut.saisie.carte.numero.as_ref(), "n° ", "", "sans numéro");
    Err(refus(format!(
        "Un papier du contrat {} est parti sans dire la version de l'engagement qu'il portait, et l'engagement a été validé de nouveau depuis : ce qu'il a dit ne se retrouve pas.",
        numero
    )))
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
    /// L'avenant parti et pas signe qui n'attend plus : l'engagement est revenu a ce que dit le papier signe.
    pub n_attend_plus: Option<Papier>,
    /// Le numero de l'avenant a faire : le suivant du dernier avenant signe (celui qui attend se refait sous le sien).
    pub avenant_suivant: crate::numeros::NumeroDAvenant,
}

impl EtatDesPapiers {
    /// Le papier se refait (`AFaire::Contrat` ou `AFaire::Avenant`).
    pub fn a_refaire(&self) -> bool {
        matches!(self.a_faire, AFaire::Contrat { .. } | AFaire::Avenant { .. })
    }

    /// LE PAPIER IMPRIME A DEMANDER : celui qui attend, remis en main propre, et qui se refait. Il a pu revenir signe sans
    /// que le logiciel le sache : on demande s'il est signe avant de le refaire, et rien ne le refait sans la reponse.
    pub fn a_demander(&self) -> Option<&Papier> {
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
    /// signer, d'ou court son echeance (`accord_des_parties`) ; `None` pour un contrat signe hors du logiciel, dont
    /// l'engagement ne garde pas quand ce qu'il disait a change.
    Avenant { depuis: Option<VersionDeLEngagement>, accord: Option<Moment> },
    /// Ce qui est parti ne se compare pas a l'engagement (la phrase dit pourquoi) : rien ne se propose pour ce contrat.
    Inconnu(String),
}

/// CE QUE DIT LE CONTRAT A-T-IL CHANGE entre la version `depuis` et la saisie presente (`presente`, telle que le contrat la
/// voit) : ses clauses (sauf une rupture seule, `seule_la_rupture`), ou, ses clauses egales, la remuneration qu'il dit
/// (`remuneration_changee`) quand son texte en change (`avenant_modifie` : une erreur remonte). `None` : un contrat signe
/// hors du logiciel, compare a son premier mois : un terme date depuis.
fn change_depuis(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, regles: &R<droit::catalogue::Regles>, v: &Valide, depuis: Option<VersionDeLEngagement>,
    presente: Option<&stock::Saisie>, mensuel: bool,
) -> R<bool> {
    let Some(depuis) = depuis else {
        return Ok(clauses(presente, mensuel).is_some_and(|c| !c.avenants.is_empty()));
    };
    if Some(depuis) == v.version() {
        return Ok(false);
    }
    let passee = version_du_papier(v, depuis)?;
    let partie = passee.saisie().map(|s| saisie_du_contrat(regles, s)).transpose()?;
    let partie = partie.as_ref();
    if clauses(partie, mensuel) != clauses(presente, mensuel) {
        return Ok(!partie.zip(presente).is_some_and(|(partie, presente)| seule_la_rupture(partie, presente)));
    }
    if mensuel || !remuneration_changee(&v.objet, &ctx.lu, passee, v.objet.brut.valide.as_ref())? {
        return Ok(false);
    }
    avenant_modifie(ctx, compagnie, v, depuis)
}

/// LA REMUNERATION QUE LE CONTRAT DIT A-T-ELLE CHANGE, ses clauses restant les memes : un recalcul (une regle datee, le
/// code qui calcule) change ce que la version partie payait (Leandre, 02/12/2026 : « si on recalcule, […] ça doit
/// obligatoirement déclencher un avenant »). Chaque mois que la version partie `passee` a ecrit se compare a la paie
/// presente (`actuelle`) du meme mois : ses lignes de remuneration dont la rubrique change le contrat
/// (`droit::catalogue::ne_change_pas_le_contrat`), leurs montants et ce qu'elles paient, hors de leur libelle et des
/// heures qu'elles disent. Les lignes d'un arret ou d'une suspension (`arret_de_travail`, `suspension`) et leur maintien
/// (`retabli`) n'y entrent pas : ce qui arrive apres la signature ne change pas ce qui a ete convenu. Un mois que l'une
/// des deux n'a pas ne se compare pas : ses clauses le disent. L'avenant ne se demande que s'il modifie un article
/// (`avenant_modifie`).
fn remuneration_changee(o: &Objet, lu: &droit::contexte::LuDeLaCompagnie, passee: stock::Version, actuelle: Option<&stock::Validation>) -> R<bool> {
    let Some(actuelle) = actuelle else { return Ok(false) };
    let regles = lu.regles();
    let du_contrat = |p: &PaieEcrite, m: Mois| -> R<Vec<crate::calcul::LigneBrut>> {
        let mut out = Vec::new();
        for l in &p.paie.remuneration {
            if l.arret_de_travail || l.retabli || lu.catalogues()?.rubrique(&l.code, &m.premier_jour())?.suspension {
                continue;
            }
            if !droit::catalogue::ne_change_pas_le_contrat(&regles.as_ref().map_err(Clone::clone)?.de(&l.code))? {
                out.push(crate::calcul::LigneBrut { heures_faites: None, libelle: String::new(), ..l.clone() });
            }
        }
        Ok(out)
    };
    for m in crate::paies::mois_ecrits(&lu.racine, o)? {
        let (Some(a), Some(b)) = (paie_ecrite_de_la_version(&lu.racine, o, passee, m)?, paie_ecrite_de_la_version(&lu.racine, o, stock::Version::Presente(actuelle), m)?) else { continue };
        if !Arc::ptr_eq(&a, &b) && du_contrat(&a, m)? != du_contrat(&b, m)? {
            return Ok(true);
        }
    }
    Ok(false)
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
    v.version_numero(depuis).ok_or_else(|| {
        let numero = crate::numeros::numero_dit(v.objet.brut.saisie.carte.numero.as_ref(), "n° ", "", "sans numéro");
        refus(format!("La version de l'engagement sur laquelle un papier du contrat {} est parti ne se retrouve pas : ce qu'il a dit ne se compare pas à l'engagement.", numero))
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
/// du salarie et la saisie du mois telles que son calcul les a lues (`fiches`, `MOIS_LU`) ; `None` si cette version n'a
/// pas de paie pour ce mois. Elle porte le numero de son bulletin quand ses documents sont partis.
fn paie_de_la_version(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois) -> R<Option<Paie>> {
    let Some(ecrite) = paie_ecrite_de_la_version(&ctx.racine, o, version, mois)? else { return Ok(None) };
    let Some(vue) = vue_de_la_version(o, version, mois, &ctx.lu.catalogues)? else { return Ok(None) };
    let data = crate::saisie::VueDuMois { mois, taux_cachet: ecrite.saisie_du_mois.taux_cachet.clone(), engagements: vec![vue] };
    let eng = relire::engagements_ecrits(ctx, compagnie, &data, &[&ecrite.paie])?.pop().ok_or_else(|| socle::echec::paie_illisible("paie"))?;
    let lue = relire::paie_sur_ses_fiches(ctx, compagnie, eng, &ecrite.paie, &ecrite.fiches)?;
    Ok(Some(paie_sur_son_ecrite(lue, &ecrite)))
}

/// LA PAIE DE `mois` QUE LA VERSION `version` DE `o` A ECRITE, relue de ce qu'elle a ecrit et de lui seul : son
/// engagement compris (`Engagement::de_sa_forme`), sur les fiches que son calcul a lues ; `None` si cette version n'a
/// pas de paie pour ce mois. C'est ce que le contrat disait sur cette version (l'ancien texte d'un avenant) : rien ne s'y
/// recalcule, rien ne s'y relit d'aujourd'hui (ni la saisie, ni le jour du versement, ni l'emploi).
pub fn paie_ecrite_relue(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, version: stock::Version, mois: Mois) -> R<Option<Paie>> {
    let Some(ecrite) = paie_ecrite_de_la_version(&ctx.racine, o, version, mois)? else { return Ok(None) };
    let eng = crate::Engagement::de_sa_forme(&ecrite.paie.engagement, crate::qui_de(&ecrite.fiches.paie.fiche.champs)?);
    relire::paie_sur_ses_fiches(ctx, compagnie, eng, &ecrite.paie, &ecrite.fiches).map(Some)
}

/// LA PAIE DECLAREE de `mois` : celle que la version sur laquelle la derniere DSN qui a declare ce mois est partie a
/// ecrite (`paie_de_la_version`) (regle 4 : ce qui est declare se lit, il ne se recalcule pas) ; `None` si aucune DSN
/// n'a declare ce mois pour l'engagement `o`.
pub fn paie_declaree(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, o: &Objet, departs: &Departs, mois: Mois) -> R<Option<Paie>> {
    match version_de_la_dsn(ctx, o, departs, mois)? {
        Some(v) => paie_de_la_version(ctx, compagnie, o, v, mois),
        None => Ok(None),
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
            .ok_or_else(|| socle::refus!("{} : la version {} sur laquelle une DSN a declare {} n'a pas de paie de ce mois", qui_de(ctx, o), n, mois))?;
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
                    "{} : une correction de {} est deja partie dans la DSN de {}, posterieure a {}. Une correction se porte dans un mois posterieur au dernier qui a declare le contrat.",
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
/// derniere a declaree (la paie elle-meme, pas le prelevement ni le compteur de conges, que la DSN ne corrige pas) ; vide
/// quand aucune DSN n'a declare ce mois pour lui. `None` : rien a corriger, ou pas de paie presente de ce mois. La couche
/// des declarations dit si le mois se corrige ainsi (sa DSN partie, son annule-et-remplace passe). Les paies declarees ne
/// se relisent que quand la correction est due.
pub fn correction_due(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs, mois: Mois, avant: Option<Mois>) -> R<Option<Vec<Declaree>>> {
    let Some(presente) = v.paie_ecrite(&ctx.racine, mois)? else { return Ok(None) };
    let Some(&(_, derniere)) = versions_declarees(ctx, &v.objet, departs, mois, avant)?.last() else { return Ok(Some(Vec::new())) };
    if Some(derniere) == v.version() {
        return Ok(None);
    }
    let ecrite = version_ecrite(ctx, &v.objet, derniere)?.map(|x| paie_ecrite_de_la_version(&ctx.racine, &v.objet, x, mois)).transpose()?.flatten();
    if ecrite.is_some_and(|e| egales_sans_avis(&e.paie, &presente.paie)) {
        return Ok(None);
    }
    Ok(Some(paies_declarees(ctx, compagnie, &v.objet, departs, mois, avant)?))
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

/// La phrase d'un recalcul, pour l'ecran : « Recalculé le JJ/MM/AAAA : taux de PAS reçu. »
pub fn phrase_du_recalcul(r: &Recalcul) -> Option<String> {
    // Un instant se dit par son jour.
    Some(format!("Recalculé le {} : {}.", r.le.jour_de_paris().jj_mm_aaaa(), r.raison))
}

